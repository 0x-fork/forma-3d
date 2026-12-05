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
