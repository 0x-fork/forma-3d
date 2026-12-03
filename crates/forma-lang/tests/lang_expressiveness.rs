use forma_core::boolean::has_self_intersections;
use forma_core::spatial::clearance;
use forma_core::{MeshInvariants, Scene};
use forma_lang::{eval_script, Dialect};

fn eval_strict(script: &str) -> (Scene, forma_core::Observation) {
    let mut s = Scene::new();
    s.strict_manifold = true;
    let obs = eval_script(&mut s, Dialect::Pipe, script)
        .unwrap_or_else(|e| panic!("script failed:\n{script}\nerr: {e}"));
    assert!(obs.ok, "expected ok observation, got: {}", obs.text);
    (s, obs)
}

#[test]
fn test_trig_tan_atan_atan2() {
    // Use box dimensions computed from tan, atan, atan2 to verify exact numeric values.
    let (s, _) = eval_strict(
        r#"
a = tan(pi / 4)
b = atan(1) / (pi / 4)
c = atan2(1, -1) / (3 * pi / 4)
d = atan2(y=1, x=0) / (pi / 2)
p = box(a, b, c + d)
"#,
    );
    let m = s.get_part("p").unwrap();
    let sz = m.aabb().size();
    assert!((sz.x - 1.0).abs() < 1e-6, "tan(pi/4)={}", sz.x);
    assert!((sz.y - 1.0).abs() < 1e-6, "atan(1)/(pi/4)={}", sz.y);
    assert!((sz.z - 2.0).abs() < 1e-6, "atan2 sum={}", sz.z);

    // Reject extra positional args and unknown kwargs
    let mut s2 = Scene::new();
    assert!(eval_script(&mut s2, Dialect::Pipe, "p = box(tan(1, 2), 1, 1)").is_err());
    assert!(eval_script(&mut s2, Dialect::Pipe, "p = box(atan2(1, 2, 3), 1, 1)").is_err());
    assert!(eval_script(&mut s2, Dialect::Pipe, "p = box(atan2(z=1, x=1), 1, 1)").is_err());
}

#[test]
fn test_underscore_local_mesh_vars_not_in_scene() {
    let (s, _) = eval_strict(
        r#"
_blank = box(10, 10, 2)
_bore = cyl(2, 8)
_boss = cyl(3.5, 4, z0=-1)
part = _blank | add(_boss) | cut(_bore)
other = cyl(1, 2, at=(20, 0, 0))
"#,
    );
    let names = s.part_names();
    assert_eq!(names, vec!["other".to_string(), "part".to_string()]);
    assert!(s.get_part("_blank").is_err());
    assert!(s.get_part("_bore").is_err());
    assert!(s.get_part("_boss").is_err());

    let inv = MeshInvariants::compute(s.get_part("part").unwrap());
    assert!(inv.watertight && inv.non_manifold_edges == 0 && inv.boundary_edges == 0);
    assert_eq!(inv.genus, 1);
}

#[test]
fn test_list_comprehensions_in_at_and_extrude2d() {
    // Circular bolt-hole pattern via list comprehension in `at=[...]`
    let (s, _) = eval_strict(
        r#"
n = 6
r = 12
flange = cyl(18, 3)
  | cut(cyl(5, 5))
  | cut(cyl(1.8, 5), at=[(r * cos(2 * pi * i / n), r * sin(2 * pi * i / n), 0) for i in range(n)])
"#,
    );
    let m = s.get_part("flange").unwrap();
    let inv = MeshInvariants::compute(m);
    assert!(inv.watertight && inv.non_manifold_edges == 0 && inv.boundary_edges == 0);
    assert_eq!(inv.genus, 7, "1 center bore + 6 bolt holes => genus 7");

    // 2D polygon extrusion from list comprehension + 2-arg & 3-arg range + shadowing preservation
    let (s2, _) = eval_strict(
        r#"
i = 7
pts = [(10 * cos(2 * pi * i / 12), 10 * sin(2 * pi * i / 12)) for i in range(12)]
poly = extrude2d(pts, 0, 4)
# Verify outer `i` was NOT overwritten by loop variable `i`
marker = box(i, 1, 1, at=(25, 0, 0))
# 2-arg and 3-arg range (including negative step)
pins = cyl(0.5, 2, at=[(k * 3, 0, 0) for k in range(2, 10, 2)])
rev_pins = cyl(0.5, 2, at=[(k * 3, 5, 0) for k in range(8, 0, -2)])
# Regular list literals still work
reg = extrude2d([(0, 0), (2, 0), (2, 2), (0, 2)], 0, 1)
"#,
    );
    let poly_inv = MeshInvariants::compute(s2.get_part("poly").unwrap());
    assert!(poly_inv.watertight && poly_inv.non_manifold_edges == 0);
    assert!((s2.get_part("marker").unwrap().aabb().size().x - 7.0).abs() < 1e-6);
    assert!(MeshInvariants::compute(s2.get_part("pins").unwrap()).watertight);
    assert!(MeshInvariants::compute(s2.get_part("rev_pins").unwrap()).watertight);
    assert!(MeshInvariants::compute(s2.get_part("reg").unwrap()).watertight);

    // Safety limits: >512 iterations, step == 0, non-integer bounds
    let mut s_err = Scene::new();
    let err_cap = eval_script(&mut s_err, Dialect::Pipe, "xs = [i for i in range(513)]").unwrap_err();
    assert!(err_cap.contains("exceeds limit"), "err={err_cap}");

    let err_zero = eval_script(&mut s_err, Dialect::Pipe, "xs = [i for i in range(0, 10, 0)]").unwrap_err();
    assert!(err_zero.contains("step must not be 0"), "err={err_zero}");

    let err_frac = eval_script(&mut s_err, Dialect::Pipe, "xs = [i for i in range(3.5)]").unwrap_err();
    assert!(err_frac.contains("whole integers"), "err={err_frac}");
}

#[test]
fn test_parametric_def_macros() {
    let (s, _) = eval_strict(
        r#"
outer_x = 42

def ring_pts(n, r, z=0) = [(r * cos(2 * pi * i / n), r * sin(2 * pi * i / n), z) for i in range(n)]

def bolt_flange(outer_r, inner_r=outer_r * 0.3, h=3, n_bolts=6) = cyl(outer_r, h, z0=0)
  | cut(cyl(inner_r, h + 2, z0=-1))
  | cut(cyl(outer_r * 0.08, h + 2, z0=-1), at=ring_pts(n_bolts, outer_r * 0.7))

# Positional, keyword, and default arguments
f1 = bolt_flange(15)
f2 = bolt_flange(outer_r=12, n_bolts=4, h=5) | move(40, 0, 0)
check_outer = box(outer_x, 1, 1, at=(0, 30, 0))
"#,
    );
    // Macro parameters must not pollute scene parts
    let names = s.part_names();
    assert_eq!(names, vec!["check_outer", "f1", "f2"]);

    let inv1 = MeshInvariants::compute(s.get_part("f1").unwrap());
    assert!(inv1.watertight && inv1.non_manifold_edges == 0 && inv1.boundary_edges == 0);
    assert_eq!(inv1.genus, 7, "center bore + 6 bolts");

    let inv2 = MeshInvariants::compute(s.get_part("f2").unwrap());
    assert!(inv2.watertight && inv2.non_manifold_edges == 0 && inv2.boundary_edges == 0);
    assert_eq!(inv2.genus, 5, "center bore + 4 bolts");
    assert!((s.get_part("f2").unwrap().aabb().size().z - 5.0).abs() < 1e-6);
    assert!((s.get_part("check_outer").unwrap().aabb().size().x - 42.0).abs() < 1e-6);

    // Shadowing restoration: outer param `x` preserved after macro call
    let (s_sh, _) = eval_strict(
        r#"
x = 10
def double_box(x) = box(x * 2, 1, 1)
a = double_box(3)
b = box(x, 1, 1, at=(0, 10, 0))
"#,
    );
    assert!((s_sh.get_part("a").unwrap().aabb().size().x - 6.0).abs() < 1e-6);
    assert!((s_sh.get_part("b").unwrap().aabb().size().x - 10.0).abs() < 1e-6);

    // Recursion limit rejection (self-recursion and mutual recursion)
    let mut s_err = Scene::new();
    let err_rec = eval_script(&mut s_err, Dialect::Pipe, "def inf(n) = inf(n + 1)\nx = inf(0)").unwrap_err();
    assert!(err_rec.contains("call depth exceeds limit"), "err={err_rec}");

    let err_mut = eval_script(
        &mut s_err,
        Dialect::Pipe,
        "def a(n) = b(n)\ndef b(n) = a(n)\nx = a(1)",
    )
    .unwrap_err();
    assert!(err_mut.contains("call depth exceeds limit"), "err={err_mut}");

    // Disallow redefining built-in names
    for builtin in ["box", "cut", "gear", "sin", "atan2", "bevel"] {
        let err = eval_script(&mut s_err, Dialect::Pipe, &format!("def {builtin}(x) = x")).unwrap_err();
        assert!(err.contains("cannot redefine built-in"), "builtin={builtin}, err={err}");
    }

    // Reject unknown kwargs, non-default after default, duplicate param
    let err_kw = eval_script(&mut s_err, Dialect::Pipe, "def f(a=1) = box(a,1,1)\np = f(b=2)").unwrap_err();
    assert!(err_kw.contains("unknown keyword argument 'b'"), "err={err_kw}");

    let err_ord = eval_script(&mut s_err, Dialect::Pipe, "def f(a=1, b) = box(a,b,1)").unwrap_err();
    assert!(err_ord.contains("non-default parameter"), "err={err_ord}");
}

#[test]
fn test_gear_standalone_bore_and_features() {
    // 1. Standalone gear without bore
    let (s1, _) = eval_strict("g = gear(20, module=2.0, h=8.0, z0=0)");
    let g1 = s1.get_part("g").unwrap();
    let inv1 = MeshInvariants::compute(g1);
    assert!(inv1.watertight && inv1.non_manifold_edges == 0 && inv1.boundary_edges == 0);
    assert_eq!(inv1.genus, 0);
    assert!(!has_self_intersections(g1));
    let bb1 = g1.aabb();
    assert!((bb1.min.z - 0.0).abs() < 1e-6);
    assert!((bb1.max.z - 8.0).abs() < 1e-6);
    // Exact outer diameter = m * (z + 2) = 2 * 22 = 44.0
    assert!((bb1.size().x - 44.0).abs() < 1e-3, "outer diam X={}", bb1.size().x);
    assert!(g1.faces.iter().any(|f| f.tags.iter().any(|t| t == "top")));
    assert!(g1.faces.iter().any(|f| f.tags.iter().any(|t| t == "bottom")));
    assert!(g1.faces.iter().any(|f| f.tags.iter().any(|t| t == "side")));

    // 2. Gear with bore directly
    let (s2, _) = eval_strict("g = gear(teeth=24, m=2.0, height=10.0, pa=20, bore=6.0)");
    let g2 = s2.get_part("g").unwrap();
    let inv2 = MeshInvariants::compute(g2);
    assert!(inv2.watertight && inv2.non_manifold_edges == 0 && inv2.boundary_edges == 0);
    assert_eq!(inv2.genus, 1);
    assert!(!has_self_intersections(g2));

    // 3. Gear with hub + keyway + 6 lightening holes via list comprehension
    let (s3, _) = eval_strict(
        r#"
_hub = cyl(10, 16)
_keyway = box(4, 3, 20, at=(6.0, 0, 0))
_bore = cyl(5.5, 20)
wheel = gear(32, m=2.0, h=10.0)
  | add(_hub)
  | cut(_bore)
  | cut(_keyway)
  | cut(cyl(3.2, 14), at=[(19 * cos(2 * pi * i / 6), 19 * sin(2 * pi * i / 6), 0) for i in range(6)])
"#,
    );
    assert_eq!(s3.part_names(), vec!["wheel"]);
    let w = s3.get_part("wheel").unwrap();
    let inv3 = MeshInvariants::compute(w);
    assert!(inv3.watertight && inv3.non_manifold_edges == 0 && inv3.boundary_edges == 0);
    assert_eq!(inv3.genus, 7, "1 keyed central bore + 6 lightening holes => genus 7");
}

#[test]
fn test_two_meshing_gears_positive_clearance_and_exact_diameters() {
    let (s, obs) = eval_strict(
        r#"
units("mm")
m = 2.0
z1 = 16
z2 = 32
center_dist = m * (z1 + z2) / 2

g1 = gear(z1, m=m, h=10, bore=5, z0=0)
g2 = gear(z2, m=m, h=10, bore=8, rot=(0, 0, 180 / z2), at=(center_dist, 0, 0), z0=0)
gap = clearance(g1, g2)
"#,
    );
    let m1 = s.get_part("g1").unwrap();
    let m2 = s.get_part("g2").unwrap();
    let inv1 = MeshInvariants::compute(m1);
    let inv2 = MeshInvariants::compute(m2);
    assert!(inv1.watertight && inv1.non_manifold_edges == 0 && inv1.boundary_edges == 0);
    assert!(inv2.watertight && inv2.non_manifold_edges == 0 && inv2.boundary_edges == 0);
    assert_eq!(inv1.genus, 1);
    assert_eq!(inv2.genus, 1);
    assert!(!has_self_intersections(m1));
    assert!(!has_self_intersections(m2));

    // Exact outer diameters: da1 = m*(z1+2) = 36.0, da2 = m*(z2+2) = 68.0
    // Pitch diameters: dp1 = m*z1 = 32.0, dp2 = m*z2 = 64.0, center distance = 48.0
    let bb1 = m1.aabb();
    let bb2 = m2.aabb();
    assert!((bb1.size().x - 36.0).abs() < 1e-3, "g1 outer diam={}", bb1.size().x);
    assert!((bb1.min.x + 18.0).abs() < 1e-3 && (bb1.max.x - 18.0).abs() < 1e-3);
    // g2 is rotated by 180/32 = 5.625 deg; its outer diameter in XY is still ~68.0 (within cos(5.625deg))
    let expected_d2 = 68.0;
    assert!(
        (bb2.size().x - expected_d2 * (5.625_f64.to_radians()).cos()).abs() < 0.25,
        "g2 bbox X size={}",
        bb2.size().x
    );
    let c1 = (bb1.min.x + bb1.max.x) * 0.5;
    let c2 = (bb2.min.x + bb2.max.x) * 0.5;
    assert!(((c2 - c1) - 48.0).abs() < 1e-3, "center distance={}", c2 - c1);

    // Meshing teeth overlap in X bounding box (bb1.max.x = 18 > bb2.min.x ~= 14.16)
    // YET exact 3D mesh clearance is strictly positive (no collision!).
    assert!(bb1.max.x > bb2.min.x + 2.0, "gears should actually interleave/mesh in X");
    let rep = clearance(m1, m2);
    assert!(
        rep.min_distance > 0.01 && !rep.intersecting,
        "expected positive meshing clearance without collision, got dist={} intersecting={} obs={}",
        rep.min_distance,
        rep.intersecting,
        obs.text
    );
}

#[test]
fn test_gear_edge_cases_and_validation() {
    // Extreme small tooth count + high pressure angle (pointed tooth truncation) stays watertight
    let (s_ext, _) = eval_strict("g = gear(4, m=2.0, h=5.0, pa=45)");
    let g_ext = s_ext.get_part("g").unwrap();
    let inv_ext = MeshInvariants::compute(g_ext);
    assert!(inv_ext.watertight && inv_ext.non_manifold_edges == 0 && inv_ext.boundary_edges == 0);
    assert!(!has_self_intersections(g_ext));

    // Max tooth count (200) with bore stays watertight and clean
    let (s_big, _) = eval_strict("g = gear(200, m=1.0, h=4.0, bore=40.0)");
    let g_big = s_big.get_part("g").unwrap();
    let inv_big = MeshInvariants::compute(g_big);
    assert!(inv_big.watertight && inv_big.non_manifold_edges == 0 && inv_big.boundary_edges == 0);
    assert_eq!(inv_big.genus, 1);

    // Invalid parameters rejected cleanly
    let mut s = Scene::new();
    for bad in [
        "g = gear(3, m=1, h=1)",
        "g = gear(201, m=1, h=1)",
        "g = gear(16, m=0, h=1)",
        "g = gear(16, m=1, h=0)",
        "g = gear(16, m=1, h=1, pa=4)",
        "g = gear(16, m=1, h=1, pa=50)",
        "g = gear(16, m=2, h=5, bore=13.5)", // root radius is 13.5 -> must fail
        "g = gear(16, m=2, h=5, bore=-1)",
    ] {
        assert!(eval_script(&mut s, Dialect::Pipe, bad).is_err(), "expected error for: {bad}");
    }
}

#[test]
fn test_scalar_persistence_across_eval_and_rollback() {
    let mut s = Scene::new();
    s.strict_manifold = true;

    // Eval 1: define shared gear parameters (non-`_` scalars persist; `_tmp` stays local)
    let obs1 = eval_script(
        &mut s,
        Dialect::Pipe,
        r#"
units("mm")
m = 2.0
z1 = 16
z2 = 32
h = 10.0
_local_only = 999.0
"#,
    )
    .unwrap();
    assert!(obs1.ok);
    assert_eq!(s.get_scalar("m"), Some(2.0));
    assert_eq!(s.get_scalar("_local_only"), None);

    // Eval 2: reference scalars from Eval 1 without re-declaring them
    let obs2 = eval_script(
        &mut s,
        Dialect::Pipe,
        r#"
center_dist = m * (z1 + z2) / 2
pinion = gear(z1, m=m, h=h, bore=5, z0=0) | mat("blue", color=(0.3, 0.55, 0.85))
wheel = gear(z2, m=m, h=h, bore=8, rot=(0, 0, 180 / z2), at=(center_dist, 0, 0), z0=0) | mat("gold", color=(0.82, 0.68, 0.30))
"#,
    )
    .unwrap();
    assert!(obs2.ok);
    assert_eq!(s.part_names(), vec!["pinion", "wheel"]);
    assert_eq!(s.get_scalar("center_dist"), Some(48.0));

    // `_local_only` did NOT leak across evals
    assert!(eval_script(&mut s, Dialect::Pipe, "x = _local_only").is_err());

    // Failed eval rolls back scalar mutations cleanly
    assert!(eval_script(&mut s, Dialect::Pipe, "m = 99.0\nbad = box(0, 1, 1)").is_err());
    assert_eq!(s.get_scalar("m"), Some(2.0));

    // Multi-part scene preview PNG renders both parts cleanly
    let png = s.render_preview_scene_bytes(256).unwrap();
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(png.len() > 2000);
}
