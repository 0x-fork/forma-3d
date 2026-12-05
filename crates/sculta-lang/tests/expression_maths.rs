//! Expression maths in Sculta-Pipe: the `%` operator, rounding and range functions, and seeded `rand`.
use sculta_core::Scene;
use sculta_lang::{eval_script, Dialect};

fn run(src: &str) -> Result<Scene, String> {
    let mut s = Scene::new();
    eval_script(&mut s, Dialect::Pipe, src)?;
    Ok(s)
}

/// Value of one expression, read back as the scalar `v`.
fn num(expr: &str) -> f64 {
    let s = run(&format!("v = {expr}")).unwrap_or_else(|e| panic!("{expr}: {e}"));
    s.get_scalar("v").unwrap_or_else(|| panic!("{expr}: no scalar"))
}

/// Compares bit patterns, so `-0.0` never passes for `0.0`.
fn assert_num(expr: &str, want: f64) {
    let got = num(expr);
    assert_eq!(got.to_bits(), want.to_bits(), "{expr} = {got:?}, want {want:?}");
}

/// Runs a whole script and checks the scalar `v`, bit for bit.
fn assert_num_in(src: &str, want: f64) {
    let got = run(src).unwrap_or_else(|e| panic!("{src}: {e}")).get_scalar("v");
    assert_eq!(got.map(f64::to_bits), Some(want.to_bits()), "{src}: v = {got:?}, want {want:?}");
}

fn err(src: &str) -> String {
    match run(src) {
        Ok(_) => panic!("expected an error from: {src}"),
        Err(e) => e,
    }
}

#[test]
fn percent_is_the_floored_remainder_with_the_sign_of_the_divisor() {
    assert_num("7 % 3", 1.0);
    assert_num("-1 % 3", 2.0);
    assert_num("7 % -3", -2.0);
    assert_num("-7 % -3", -1.0);
    assert_num("5.5 % 2", 1.5);
    assert_num("6 % 3", 0.0);
    assert_num("-6 % 3", 0.0);
    assert_num("6 % -3", 0.0);
}

#[test]
fn percent_binds_like_multiply_and_divide_from_the_left() {
    assert_num("2 + 7 % 3", 3.0);
    assert_num("8 / 4 % 3", 2.0);
    assert_num("7 % 4 * 2", 6.0);
    assert_num("-7 % 3", 2.0);
}

#[test]
fn percent_by_zero_is_an_arithmetic_error() {
    assert_eq!(err("x = 2\nv = x % 0"), "line 2: arithmetic: '%' by zero");
    assert_eq!(err("v = 1 / 0"), "line 1: arithmetic: non-finite numeric result (inf)");
}

#[test]
fn percent_works_on_numbers_only() {
    assert_eq!(err("v = \"a\" % 2"), "line 1: arithmetic: expected number");
    assert_eq!(err("v = 2 % box(1, 1, 1)"), "line 1: arithmetic: expected number");
}

#[test]
fn a_stray_percent_is_a_clear_syntax_error() {
    assert_eq!(err("v = % 2"), "line 1: unexpected '%'");
    assert_eq!(err("v = 2 %"), "line 1: unexpected end of input");
}

#[test]
fn percent_by_tiny_or_huge_numbers_is_an_exact_value() {
    // The same values as Python's `%`.
    assert_num("1 % 1e-300", 8.963186528039712e-301);
    assert_num("-1 % 1e-300", 1.0368134719602886e-301);
    assert_num("1e300 % 7", 1.0);
}

#[test]
fn percent_inside_strings_and_comments_is_still_text() {
    let s = run("v = 2 # 50% of 4\nm = box(1, 1, 1) | mat(\"100%\")").unwrap();
    assert_eq!(s.get_scalar("v"), Some(2.0));
}

#[test]
fn floor_ceil_and_round_give_whole_numbers() {
    for (expr, want) in [
        ("floor(2.7)", 2.0),
        ("floor(-2.2)", -3.0),
        ("floor(2.5)", 2.0),
        ("floor(3)", 3.0),
        ("ceil(2.2)", 3.0),
        ("ceil(-2.7)", -2.0),
        ("ceil(2.5)", 3.0),
        ("ceil(-3)", -3.0),
        ("round(2.4)", 2.0),
        ("round(2.6)", 3.0),
        ("round(-2.6)", -3.0),
        ("round(4)", 4.0),
        ("floor(x=7.5)", 7.0),
    ] {
        assert_num(expr, want);
    }
}

#[test]
fn round_takes_halves_away_from_zero() {
    assert_num("round(0.5)", 1.0);
    assert_num("round(2.5)", 3.0);
    assert_num("round(-0.5)", -1.0);
    assert_num("round(-2.5)", -3.0);
}

#[test]
fn a_zero_result_is_never_negative_zero() {
    for expr in [
        "round(-0.4)",
        "ceil(-0.4)",
        "floor(-0.0)",
        "min(-0.0, 1)",
        "max(-0.0, -1)",
        "clamp(-0.0, 0, 1)",
        "pow(-0.0, 1)",
        "-3 % 3",
    ] {
        assert_num(expr, 0.0);
    }
}

#[test]
fn min_and_max_take_two_or_more_numbers() {
    assert_num("min(3, -1)", -1.0);
    assert_num("max(3, -1)", 3.0);
    assert_num("min(4, 2, 8, 6)", 2.0);
    assert_num("max(4, 2, 8, 6)", 8.0);
    assert_num("min(2.5, 2.5)", 2.5);
}

#[test]
fn min_and_max_name_themselves_when_given_fewer_than_two() {
    assert_eq!(err("v = min(1)"), "line 1: min(): takes at least 2 positional arguments, got 1");
    assert_eq!(err("v = max()"), "line 1: max(): takes at least 2 positional arguments, got 0");
}

#[test]
fn min_and_max_are_still_selector_keywords_when_bare() {
    let s = run("a = box(2, 2, 2) | align(z, min)\nb = box(2, 2, 2) | align(z, max)").unwrap();
    assert_eq!(s.get_part("a").unwrap().aabb().min.z, 0.0);
    assert_eq!(s.get_part("b").unwrap().aabb().max.z, 0.0);
}

#[test]
fn clamp_holds_a_value_inside_its_range() {
    assert_num("clamp(5, 0, 10)", 5.0);
    assert_num("clamp(-2, 0, 10)", 0.0);
    assert_num("clamp(12, 0, 10)", 10.0);
    assert_num("clamp(0, 0, 10)", 0.0);
    assert_num("clamp(10, 0, 10)", 10.0);
    assert_num("clamp(3, 2, 2)", 2.0);
    assert_num("clamp(x=3, lo=4, hi=6)", 4.0);
}

#[test]
fn clamp_rejects_lo_above_hi() {
    assert_eq!(err("v = clamp(1, 5, 2)"), "line 1: clamp(): lo (5) must not be greater than hi (2)");
}

#[test]
fn pow_raises_and_rejects_non_finite_results() {
    assert_num("pow(2, 10)", 1024.0);
    assert_num("pow(9, 0.5)", 3.0);
    assert_num("pow(2, -1)", 0.5);
    assert_num("pow(base=3, exp=2)", 9.0);
    assert_num("pow(1, 1e308)", 1.0);
    assert_eq!(err("v = pow(-8, 1 / 3)"), "line 1: pow(): non-finite numeric result (NaN)");
    assert_eq!(err("v = pow(0, -1)"), "line 1: pow(): non-finite numeric result (inf)");
    assert_eq!(err("v = pow(10, 400)"), "line 1: pow(): non-finite numeric result (inf)");
}

#[test]
fn non_finite_literals_and_results_leave_earlier_scalars_intact() {
    let mut s = run("v = 7").unwrap();
    for call in [
        "floor(1e309)", "ceil(1e309)", "round(-1e309)", "max(1, 1e309)", "min(1, -1e309)",
        "clamp(1e309, 0, 1e309)", "min(1, 1e309)", "clamp(5, 0, 1e309)",
    ] {
        let e = eval_script(&mut s, Dialect::Pipe, &format!("v = {call}")).unwrap_err();
        assert_eq!(e, "line 1: non-finite number '1e309' (out of range)", "{call}");
        assert_eq!(s.get_scalar("v"), Some(7.0), "{call}");
    }
    let e = eval_script(&mut s, Dialect::Pipe, "v = pow(10, 400)").unwrap_err();
    assert_eq!(e, "line 1: pow(): non-finite numeric result (inf)");
    assert_eq!(s.get_scalar("v"), Some(7.0));
    assert_num("min(1, 1e308)", 1.0);
    assert_num("clamp(5, 0, 1e308)", 5.0);
}

#[test]
fn a_3_by_4_grid_from_one_comprehension() {
    let s = run("tiles = box(0.5, 0.5, 0.5, at=[(i % 3, floor(i / 3), 0) for i in range(12)])").unwrap();
    let one = run("tile = box(0.5, 0.5, 0.5)").unwrap();
    let mut want: Vec<[u64; 3]> = Vec::new();
    for y in 0..4 {
        for x in 0..3 {
            for v in &one.get_part("tile").unwrap().verts {
                want.push([(v.x + x as f64).to_bits(), (v.y + y as f64).to_bits(), v.z.to_bits()]);
            }
        }
    }
    let mut got: Vec<[u64; 3]> =
        s.get_part("tiles").unwrap().verts.iter().map(|v| [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()]).collect();
    want.sort_unstable();
    got.sort_unstable();
    assert_eq!(got, want);
}

#[test]
fn new_function_names_stay_usable_as_variables_and_parts_like_sqrt() {
    for name in ["sqrt", "floor", "ceil", "round", "min", "max", "clamp", "pow"] {
        // A macro cannot take a built-in name, as on main for sqrt...
        assert_eq!(err(&format!("def {name}(x) = x")), format!("line 1: cannot redefine built-in '{name}'"));
        // ...but a variable or a part can, and a call still reaches the built-in.
        let s = run(&format!("{name} = 4\nv = {name}\n{name}_part = box(1, 1, 1)\n{name} = box(1, 1, 1)")).unwrap();
        assert_eq!(s.get_scalar("v"), Some(4.0), "{name}");
        assert!(s.get_part(name).is_ok(), "{name}");
    }
    assert_num_in("sqrt = 16\nv = sqrt(sqrt)", 4.0);
    assert_num_in("floor = 2.5\nv = floor(floor)", 2.0);
    assert_num_in("min = 3\nv = min(min, 1)", 1.0);
}

#[test]
fn a_part_named_floor_and_a_call_to_floor_share_a_script() {
    let s = run("floor = box(4, 4, 0.2, z0=0)\nstep = box(1, 1, 1, z0=floor(2.5))\nraised = floor | move(0, 0, floor(1.9))")
        .unwrap();
    assert_eq!(s.get_part("floor").unwrap().aabb().max.z, 0.2);
    assert_eq!(s.get_part("step").unwrap().aabb().min.z, 2.0);
    assert_eq!(s.get_part("raised").unwrap().aabb().min.z, 1.0);
}

#[test]
fn argument_errors_read_like_sqrt() {
    for name in ["floor", "ceil", "round"] {
        for (sqrt_src, ours) in [
            ("v = sqrt(1, 2)", format!("v = {name}(1, 2)")),
            ("v = sqrt(y=1)", format!("v = {name}(y=1)")),
            ("v = sqrt(\"a\")", format!("v = {name}(\"a\")")),
            ("v = sqrt()", format!("v = {name}()")),
        ] {
            assert_eq!(err(&ours), err(sqrt_src).replace("sqrt", name));
        }
    }
    assert_eq!(err("v = sqrt(1, 2)"), "line 1: sqrt(): takes at most 1 positional argument(s), got 2; keywords: x");
    assert_eq!(err("v = pow(1, 2, 3)"), "line 1: pow(): takes at most 2 positional argument(s), got 3; keywords: base, exp");
    assert_eq!(err("v = clamp(1, 2, 3, 4)"), "line 1: clamp(): takes at most 3 positional argument(s), got 4; keywords: x, lo, hi");
    assert!(err("v = pow(2, e=3)").starts_with("line 1: pow(): unknown keyword argument 'e'"));
    assert!(err("v = clamp(1, 0, top=3)").starts_with("line 1: clamp(): unknown keyword argument 'top'"));
    assert_eq!(err("v = min(1, x=2)"), "line 1: min(): unknown keyword argument 'x' (accepts positional arguments only)");
    assert_eq!(err("v = max(1, \"a\")"), "line 1: max(): expected number");
    assert_eq!(err("v = pow(2, \"a\")"), "line 1: pow(): expected number");
    assert_eq!(err("v = clamp(box(1, 1, 1), 0, 1)"), "line 1: clamp(): expected number");
    assert_eq!(err("v = clamp(1, 0)"), "line 1: clamp(): missing argument 'hi' (pos 2)");
}
