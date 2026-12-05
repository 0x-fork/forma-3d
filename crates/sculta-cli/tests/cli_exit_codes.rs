use std::io::Write;
use std::process::{Command, Stdio};

fn run_sculta(args: &[&str], stdin_data: &str) -> (i32, String, String) {
    let bin = env!("CARGO_BIN_EXE_sculta");
    let mut child = Command::new(bin)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn sculta binary");
    child
        .stdin
        .as_mut()
        .expect("stdin piped")
        .write_all(stdin_data.as_bytes())
        .expect("write stdin to sculta");
    let out = child.wait_with_output().expect("wait for sculta process");
    let code = out.status.code().unwrap_or(-1);
    (
        code,
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn issue_84_strict_invariant_failure_exits_with_code_3() {
    // 1. Self-intersecting torus in --strict mode exits 3
    let (code, _, stderr) = run_sculta(&["eval", "--strict", "-"], "a = torus(0.5, 1)\n");
    assert_eq!(code, 3, "expected exit code 3 for strict self-intersection, stderr={stderr}");
    assert!(stderr.contains("invariant violation"), "stderr={stderr}");

    // 2. Overlapping multi-shell array in --strict mode exits 3
    let (code2, _, stderr2) = run_sculta(
        &["eval", "--strict", "-"],
        "a = box(1, 1, 1) | array(2, step=(0.5, 0, 0), union=false)\n",
    );
    assert_eq!(code2, 3, "expected exit code 3 for overlapping shells, stderr={stderr2}");

    // 3. JSON mode still exits 3 on strict invariant failure
    let (code3, stdout3, _) = run_sculta(&["eval", "--strict", "--json", "-"], "a = torus(0.5, 1)\n");
    assert_eq!(code3, 3, "expected exit code 3 in --json mode, stdout={stdout3}");
    assert!(stdout3.contains("\"ok\":false"), "stdout={stdout3}");

    // 4. Syntax/script error still exits 1
    let (code_syn, _, _) = run_sculta(&["eval", "--strict", "-"], "a = box(1,\n");
    assert_eq!(code_syn, 1, "syntax error must still exit 1");

    // 5. Unknown flag still exits 2
    let (code_flag, _, _) = run_sculta(&["eval", "--bogus-flag"], "a = box(1,1,1)\n");
    assert_eq!(code_flag, 2, "unknown flag must still exit 2");

    // 6. Valid solid exits 0
    let (code_ok, stdout_ok, _) = run_sculta(&["eval", "--strict", "-"], "a = box(1,1,1)\n");
    assert_eq!(code_ok, 0);
    assert!(stdout_ok.contains("WT=ok"));
}

#[test]
fn output_write_errors_preserve_earlier_files_and_use_the_requested_format() {
    let dir = std::env::temp_dir().join(format!("sculta_output_errors_{}", std::process::id()));
    std::fs::create_dir(&dir).expect("create test directory");
    let glb = dir.join("part.glb");
    let png = dir.join("preview.png");
    let missing = dir.join("missing");
    let src = "part=box(1,1,1)\n";

    for (flag, file, message, scene) in [
        ("--out", "part.glb", "export failed", false),
        ("--out", "scene.glb", "scene export failed", true),
        ("--render", "preview.png", "render failed", false),
        ("--draw", "drawing.svg", "draw failed", true),
    ] {
        let dest = missing.join(file);
        for json in [false, true] {
            let mut args = vec!["eval", "--size", "128"];
            if json {
                args.push("--json");
            }
            if scene {
                args.push("--scene");
            }
            if flag != "--out" {
                args.extend(["--out", glb.to_str().expect("GLB path")]);
            }
            if flag == "--draw" {
                args.extend(["--render", png.to_str().expect("PNG path")]);
            }
            args.extend([flag, dest.to_str().expect("output path"), "-"]);
            let (code, stdout, stderr) = run_sculta(&args, src);
            assert_eq!(code, 1);
            if json {
                let value: serde_json::Value = serde_json::from_str(&stdout).expect("one JSON object");
                assert_eq!(value["ok"], false);
                assert!(value["error"].as_str().expect("error string").starts_with(message));
                assert!(stderr.is_empty(), "{stderr}");
            } else {
                assert!(stdout.is_empty(), "{stdout}");
                assert!(stderr.starts_with(&format!("ERR: {message}:")), "{stderr}");
            }
            if flag != "--out" {
                assert!(std::fs::read(&glb).expect("earlier GLB").starts_with(b"glTF"));
                std::fs::remove_file(&glb).expect("reset GLB fixture");
            }
            if flag == "--draw" {
                assert!(std::fs::read(&png).expect("earlier PNG").starts_with(b"\x89PNG"));
                std::fs::remove_file(&png).expect("reset PNG fixture");
            }
        }
    }
    std::fs::remove_dir(dir).expect("remove empty test directory");
}

#[test]
fn render_and_draw_paths_with_the_wrong_extension_are_rejected() {
    let dir = std::env::temp_dir().join(format!("sculta_render_draw_ext_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = |name: &str| dir.join(name).to_string_lossy().into_owned();
    // --render always writes PNG and --draw always writes SVG, so any other name is a usage error.
    let cases: Vec<(Vec<String>, &str, &str)> = vec![
        (vec!["eval".into(), "--render".into(), p("shot.jpg")], "--render expects a .png path", "shot.jpg"),
        (vec!["eval".into(), "--render".into(), p("shot")], "--render expects a .png path", "shot"),
        (vec!["eval".into(), "--draw".into(), p("sheet.png")], "--draw expects a .svg path", "sheet.png"),
        (vec!["eval".into(), "--scene".into(), "--draw".into(), p("scene.pdf")], "--draw expects a .svg path", "scene.pdf"),
        (vec!["render".into(), "--out".into(), p("r.jpg")], "--out expects a .png path", "r.jpg"),
        (vec!["draw".into(), "--out".into(), p("d.png")], "--out expects a .svg path", "d.png"),
    ];
    for (args, msg, file) in cases {
        let args: Vec<&str> = args.iter().map(String::as_str).chain(["-"]).collect();
        let (code, _, stderr) = run_sculta(&args, "a = box(1, 1, 1)\n");
        assert_eq!(code, 2, "{args:?}: stderr={stderr}");
        assert!(stderr.contains(msg), "{args:?}: stderr={stderr}");
        assert!(!dir.join(file).exists(), "{args:?} still wrote {file}");
    }

    // The matching extension is accepted in any case.
    let (code, _, stderr) = run_sculta(
        &["eval", "--render", &p("ok.PNG"), "--draw", &p("ok.Svg"), "-"],
        "a = box(1, 1, 1)\n",
    );
    assert_eq!(code, 0, "stderr={stderr}");
    assert!(std::fs::read(dir.join("ok.PNG")).unwrap().starts_with(b"\x89PNG"));
    assert!(std::fs::read_to_string(dir.join("ok.Svg")).unwrap().contains("<svg"));
    let _ = std::fs::remove_dir_all(&dir);
}
