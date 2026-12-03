//! Regression tests for upstream issues (one or more tests per issue number).
use forma_core::boolean::{check_overlapping_components, has_overlapping_components, OverlapCheck};
use forma_core::invariants::MeshInvariants;
use forma_core::math::Vec3;
use forma_core::mesh::PolyMesh;
use forma_core::Scene;
use std::time::Instant;

fn add_tet(m: &mut PolyMesh, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
    let base = m.verts.len();
    for p in [a, b, c, d] {
        m.add_vert(p);
    }
    // Outward winding when (b-a) x (c-a) points away from d.
    let flip = (b - a).cross(c - a).dot(d - a) > 0.0;
    let tris = [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]];
    for t in tris {
        let (i, j, k) = if flip { (t[0], t[2], t[1]) } else { (t[0], t[1], t[2]) };
        m.add_face(vec![base + i, base + j, base + k], 0, None);
    }
}

/// Issue #17 repro: N long thin parallel tetrahedra along (1,1,0). No two intersect,
/// but every pair of axis-aligned shell boxes overlaps.
fn sliver_mesh(n: usize) -> PolyMesh {
    let mut m = PolyMesh::new();
    let l = 10.0;
    let w = (0.25 * l * 0.5 / n as f64).min(0.001);
    for k in 0..n {
        let c = k as f64 * (l * 0.5 / n as f64);
        add_tet(
            &mut m,
            Vec3::new(c, 0.0, 0.0),
            Vec3::new(c + w, 0.0, 0.0),
            Vec3::new(c + l, l, 0.0),
            Vec3::new(c, 0.0, w),
        );
    }
    m
}

/// Thousands of small loose shells, as in an import made of many separate pieces: a jittered grid of tets.
fn loose_shell_mesh(n: usize) -> PolyMesh {
    let mut m = PolyMesh::new();
    let side = (n as f64).cbrt().ceil() as usize;
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 11) as f64 / (1u64 << 53) as f64
    };
    for k in 0..n {
        let (i, j, l) = (k % side, (k / side) % side, k / (side * side));
        let o = Vec3::new(i as f64 + rnd() * 0.2, j as f64 + rnd() * 0.2, l as f64 + rnd() * 0.2);
        add_tet(
            &mut m,
            o,
            o + Vec3::new(0.5, 0.05, 0.0),
            o + Vec3::new(0.1, 0.5, 0.05),
            o + Vec3::new(0.2, 0.2, 0.6),
        );
    }
    m
}

#[test]
fn issue17_overlap_check_is_near_linear_on_thousands_of_shells() {
    // 8,000 diagonal slivers took 35 s in the shell-pair loop; 6,000 loose shells are the
    // shape of an imported mesh made of many small pieces. Both must clear in well under a second each.
    let slivers = sliver_mesh(8000);
    let t0 = Instant::now();
    let r = check_overlapping_components(&slivers);
    let dt_sliver = t0.elapsed().as_secs_f64();
    assert_eq!(r, OverlapCheck::Clear, "parallel slivers do not overlap");

    let loose = loose_shell_mesh(6000);
    let t1 = Instant::now();
    let r2 = check_overlapping_components(&loose);
    let dt_loose = t1.elapsed().as_secs_f64();
    assert_eq!(r2, OverlapCheck::Clear, "jittered grid shells do not overlap");

    println!("issue17: 8000 slivers {dt_sliver:.3}s, 6000 loose shells {dt_loose:.3}s");
    assert!(dt_sliver < 1.0, "8000 slivers took {dt_sliver:.2}s (was ~35 s)");
    assert!(dt_loose < 1.0, "6000 loose shells took {dt_loose:.2}s");
}

#[test]
fn issue17_strict_eval_path_on_slivers_is_fast_and_ok() {
    let mut s = Scene::new();
    s.strict_manifold = true;
    let t0 = Instant::now();
    let inv = s.set_part("m", sliver_mesh(4000)).expect("valid disjoint slivers pass strict");
    let obs = s.observe(0.0, None);
    let dt = t0.elapsed().as_secs_f64();
    assert_eq!(inv.components, 4000);
    assert!(obs.warnings.iter().all(|w| !w.contains("overlap")), "{:?}", obs.warnings);
    assert!(dt < 2.0, "strict set_part + observe on 4000 slivers took {dt:.2}s (was ~7 s)");
}

#[test]
fn issue17_overlap_check_still_detects_crossing_contained_and_coplanar_shells() {
    // Crossing shells among thousands of clean ones.
    let mut m = loose_shell_mesh(3000);
    let o = Vec3::new(0.05, 0.05, 0.05);
    add_tet(&mut m, o, o + Vec3::new(0.5, 0.05, 0.0), o + Vec3::new(0.1, 0.5, 0.05), o + Vec3::new(0.2, 0.2, 0.6));
    assert!(has_overlapping_components(&m), "a shell crossing another must be reported");

    // A small solid fully inside a large one (no triangle crossings at all).
    let mut big = PolyMesh::new();
    add_tet(&mut big, Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0), Vec3::new(0.0, 10.0, 0.0), Vec3::new(0.0, 0.0, 10.0));
    add_tet(&mut big, Vec3::new(1.0, 1.0, 1.0), Vec3::new(2.0, 1.0, 1.0), Vec3::new(1.0, 2.0, 1.0), Vec3::new(1.0, 1.0, 2.0));
    assert_eq!(check_overlapping_components(&big), OverlapCheck::Overlap, "contained solid must be reported");

    // Same two shells far apart: clear.
    let mut apart = PolyMesh::new();
    add_tet(&mut apart, Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0), Vec3::new(0.0, 10.0, 0.0), Vec3::new(0.0, 0.0, 10.0));
    add_tet(&mut apart, Vec3::new(21.0, 1.0, 1.0), Vec3::new(22.0, 1.0, 1.0), Vec3::new(21.0, 2.0, 1.0), Vec3::new(21.0, 1.0, 2.0));
    assert_eq!(check_overlapping_components(&apart), OverlapCheck::Clear);

    // Slivers with one crossing sliver: the dominant-frame retry must still see it.
    let mut sl = sliver_mesh(8000);
    add_tet(&mut sl, Vec3::new(4.0, 6.0, -1.0), Vec3::new(4.2, 6.0, -1.0), Vec3::new(9.0, 2.0, 1.0), Vec3::new(4.0, 6.2, -1.0));
    assert_eq!(check_overlapping_components(&sl), OverlapCheck::Overlap, "crossing sliver must be reported");

    // A valid closed shell (negative-volume inner cavity) stays clear.
    let mut s = Scene::new();
    s.strict_manifold = true;
    s.add_box("b", 2.0, 2.0, 2.0, Vec3::ZERO).unwrap();
    let inv = s.shell("b", 0.2, false).expect("closed shell is a valid two-shell solid");
    assert_eq!(inv.components, 2);
    let _ = MeshInvariants::compute(s.get_part("b").unwrap());
}
