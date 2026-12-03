//! forma-mcp: Minimal-schema stdio JSON-RPC 2.0 MCP server (<800 o200k tokens across 4 tools).
//!
//! Tools:
//!   1. `eval`    — Execute transactional Forma-Pipe code; returns compact state & spatial diff
//!   2. `inspect` — Return scene invariants/tags or a domain topic spec without mutating state
//!   3. `tx`      — Copy-on-write snapshot control (`checkpoint`, `rollback`, `undo`, `reset`)
//!   4. `export`  — Export `.glb`, `.step`, `.3mf`, `.stl`, `.obj`, `.svg`, `.blend` (via Blender bridge), or 4-view `.png`

use forma_core::{Scene, SceneError};
use forma_lang::{eval_script, spec_topic, Dialect, SPEC_PIPE};
use serde_json::{json, Value};
use std::io::{self, Write};
use std::path::PathBuf;

struct ToolCallResult {
    is_error: bool,
    text: String,
    png_bytes: Option<Vec<u8>>,
}

impl ToolCallResult {
    fn ok(text: impl Into<String>) -> Self {
        Self {
            is_error: false,
            text: text.into(),
            png_bytes: None,
        }
    }

    fn ok_png(text: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            is_error: false,
            text: text.into(),
            png_bytes: Some(bytes),
        }
    }

    fn err(text: impl Into<String>) -> Self {
        Self {
            is_error: true,
            text: text.into(),
            png_bytes: None,
        }
    }
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn tools_schema() -> Value {
    json!([
        {
            "name": "eval",
            "description": format!("Run transactional Forma-Pipe code; returns bbox/vol/manifold diff.\n{SPEC_PIPE}"),
            "inputSchema": {
                "type": "object",
                "properties": {
                    "code": { "type": "string" },
                    "strict": { "type": "boolean" }
                },
                "required": ["code"]
            }
        },
        {
            "name": "inspect",
            "description": "Scene invariants/tags, or topic spec if topic set.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "topic": {
                        "type": "string",
                        "enum": ["deform", "curves", "uv", "remesh", "scene"],
                        "description": "Optional domain spec topic."
                    }
                }
            }
        },
        {
            "name": "tx",
            "description": "CoW snapshot: checkpoint|rollback|undo|reset.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["checkpoint", "rollback", "undo", "reset"] },
                    "tag": { "type": "string" }
                },
                "required": ["action"]
            }
        },
        {
            "name": "export",
            "description": "Export .glb/.step/.3mf/.stl/.obj/.svg/.blend or 4-view .png.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "part": { "type": "string" },
                    "scene": { "type": "boolean", "description": "Export/render all named parts together." },
                    "size": { "type": "integer", "description": "PNG preview size in px (default 512)." }
                },
                "required": ["path"]
            }
        }
    ])
}

fn handle_tool_call(scene: &mut Scene, name: &str, args: &Value) -> ToolCallResult {
    match name {
        "eval" => {
            let Some(code) = args.get("code").and_then(|v| v.as_str()) else {
                return ToolCallResult::err("ERR: missing 'code' string");
            };
            scene.strict_manifold = args.get("strict").and_then(|v| v.as_bool()).unwrap_or(true);
            match eval_script(scene, Dialect::Pipe, code) {
                Ok(obs) => ToolCallResult::ok(obs.text),
                Err(e) => ToolCallResult::err(format!("ERR: {e}")),
            }
        }
        "inspect" => {
            if let Some(topic) = args
                .get("topic")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                match spec_topic(topic) {
                    Ok(s) => ToolCallResult::ok(s),
                    Err(e) => ToolCallResult::err(format!("ERR: {e}")),
                }
            } else {
                ToolCallResult::ok(scene.observe(0.0, None).text)
            }
        }
        "tx" => {
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("");
            let tag = args.get("tag").and_then(|v| v.as_str()).unwrap_or("default");
            let res: Result<String, String> = match action {
                "checkpoint" => {
                    scene.checkpoint(tag);
                    Ok(format!("OK checkpoint '{tag}' saved (parts={})", scene.part_names().len()))
                }
                "rollback" => scene
                    .rollback(tag)
                    .map(|_| format!("OK rolled back to '{tag}'\n{}", scene.observe(0.0, None).text))
                    .map_err(|e| e.to_string()),
                "undo" => scene
                    .undo()
                    .map(|_| format!("OK undo\n{}", scene.observe(0.0, None).text))
                    .map_err(|e| e.to_string()),
                "reset" => {
                    *scene = Scene::new();
                    Ok("OK scene reset".into())
                }
                _ => Err(format!(
                    "unknown tx action '{action}' (valid: checkpoint, rollback, undo, reset)"
                )),
            };
            match res {
                Ok(msg) => ToolCallResult::ok(msg),
                Err(e) => ToolCallResult::err(format!("ERR: {e}")),
            }
        }
        "export" => {
            let Some(p) = args.get("path").and_then(|v| v.as_str()) else {
                return ToolCallResult::err("ERR: missing 'path'");
            };
            let part = args.get("part").and_then(|v| v.as_str());
            let path = PathBuf::from(p);
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_default();
            let is_scene = args.get("scene").and_then(|v| v.as_bool()).unwrap_or(false);
            if is_scene {
                if ext == "png" {
                    let sz = args.get("size").and_then(|v| v.as_u64()).unwrap_or(512) as usize;
                    let t0 = std::time::Instant::now();
                    let render_res = scene.render_preview_scene_bytes(sz).and_then(|bytes| {
                        std::fs::write(&path, &bytes)
                            .map(|()| bytes)
                            .map_err(|e| SceneError::OpFailed(e.to_string()))
                    });
                    match render_res {
                        Ok(bytes) => ToolCallResult::ok_png(
                            format!(
                                "OK rendered {sz}x{sz} scene quad preview '{p}' (parts={}) [{:.2}ms]",
                                scene.part_names().len(),
                                t0.elapsed().as_secs_f64() * 1000.0
                            ),
                            bytes,
                        ),
                        Err(e) => ToolCallResult::err(format!("ERR: {e}")),
                    }
                } else if ext == "svg" {
                    let t0 = std::time::Instant::now();
                    match scene.export_blueprint_svg_scene(&path) {
                        Ok(()) => ToolCallResult::ok(format!(
                            "OK drew scene engineering blueprint '{p}' (parts={}) [{:.2}ms]",
                            scene.part_names().len(),
                            t0.elapsed().as_secs_f64() * 1000.0
                        )),
                        Err(e) => ToolCallResult::err(format!("ERR: {e}")),
                    }
                } else {
                    match scene.export_scene_path(&path) {
                        Ok(byte_len) => ToolCallResult::ok(format!(
                            "OK exported multi-node scene '{p}' ({byte_len} bytes, parts={})",
                            scene.part_names().len()
                        )),
                        Err(e) => ToolCallResult::err(format!("ERR: {e}")),
                    }
                }
            } else if ext == "png" {
                let sz = args.get("size").and_then(|v| v.as_u64()).unwrap_or(512) as usize;
                let t0 = std::time::Instant::now();
                let render_res = scene
                    .merged_mesh(part)
                    .and_then(|mesh| {
                        forma_core::render::render_quad_png_bytes(&mesh, sz).map_err(SceneError::OpFailed)
                    })
                    .and_then(|bytes| {
                        std::fs::write(&path, &bytes)
                            .map(|()| bytes)
                            .map_err(|e| SceneError::OpFailed(e.to_string()))
                    });
                match render_res {
                    Ok(bytes) => ToolCallResult::ok_png(
                        format!(
                            "OK rendered {sz}x{sz} quad preview '{p}' [{:.2}ms]",
                            t0.elapsed().as_secs_f64() * 1000.0
                        ),
                        bytes,
                    ),
                    Err(e) => ToolCallResult::err(format!("ERR: {e}")),
                }
            } else if ext == "svg" {
                let t0 = std::time::Instant::now();
                match scene.export_blueprint_svg(&path, part) {
                    Ok(()) => ToolCallResult::ok(format!(
                        "OK drew engineering blueprint '{p}' [{:.2}ms]",
                        t0.elapsed().as_secs_f64() * 1000.0
                    )),
                    Err(e) => ToolCallResult::err(format!("ERR: {e}")),
                }
            } else {
                match scene.export(&path, part) {
                    Ok(inv) => ToolCallResult::ok(format!(
                        "OK exported '{p}' V={} F={} WT={} NM={} vol={:.3}",
                        inv.verts,
                        inv.faces,
                        if inv.watertight { "ok" } else { "BAD" },
                        inv.non_manifold_edges,
                        inv.volume
                    )),
                    Err(e) => ToolCallResult::err(format!("ERR: {e}")),
                }
            }
        }
        other => ToolCallResult::err(format!(
            "ERR: unknown tool '{other}' (valid: eval, inspect, tx, export)"
        )),
    }
}

fn tool_call_content(res: ToolCallResult) -> (Vec<Value>, bool) {
    let mut content = vec![json!({ "type": "text", "text": res.text })];
    if !res.is_error {
        if let Some(bytes) = res.png_bytes {
            if !bytes.is_empty() {
                content.push(json!({
                    "type": "image",
                    "data": base64_encode(&bytes),
                    "mimeType": "image/png"
                }));
            }
        }
    }
    (content, res.is_error)
}

fn write_line(out: &io::Stdout, payload: &Value) -> bool {
    let mut lock = io::BufWriter::new(out.lock());
    writeln!(lock, "{payload}").is_ok() && lock.flush().is_ok()
}

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut scene = Scene::new();

    loop {
        let mut line = String::new();
        match stdin.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err = json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("parse error: {e}") }
                });
                if !write_line(&stdout, &err) {
                    break;
                }
                continue;
            }
        };

        let id = req.get("id").cloned();
        let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");

        // Notifications have no id -> no response
        if id.is_none() {
            continue;
        }
        let id = id.unwrap();

        let resp = match method {
            "initialize" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "forma-mcp", "version": env!("CARGO_PKG_VERSION") }
                }
            }),
            "ping" => json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "tools": tools_schema() }
            }),
            "tools/call" => {
                let params = req.get("params").cloned().unwrap_or(json!({}));
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                // Neither stdin nor stdout lock is held across handle_tool_call (avoids lock-order
                // deadlock with scoped worker threads in boolean.rs), and panics are isolated.
                let call_res = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    handle_tool_call(&mut scene, name, &args)
                })) {
                    Ok(res) => res,
                    Err(payload) => {
                        let msg = payload
                            .downcast_ref::<&str>()
                            .copied()
                            .or_else(|| payload.downcast_ref::<String>().map(|s| s.as_str()))
                            .unwrap_or("internal panic");
                        ToolCallResult::err(format!("ERR: internal panic in tool '{name}': {msg}"))
                    }
                };
                let (content, is_err) = tool_call_content(call_res);
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": content,
                        "isError": is_err
                    }
                })
            }
            _ => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": format!("method not found: {method}") }
            }),
        };

        if !write_line(&stdout, &resp) {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_encode(&[0x89, 0x50, 0x4e, 0x47]), "iVBORw==");
    }

    #[test]
    fn schema_and_tool_parity() {
        let schema = tools_schema();
        let tools = schema.as_array().unwrap();
        let inspect = tools.iter().find(|t| t["name"] == "inspect").unwrap();
        let topic_prop = &inspect["inputSchema"]["properties"]["topic"];
        assert_eq!(
            topic_prop["enum"],
            json!(["deform", "curves", "uv", "remesh", "scene"])
        );
        assert!(topic_prop["description"].as_str().is_some());

        let export = tools.iter().find(|t| t["name"] == "export").unwrap();
        assert!(export["inputSchema"]["properties"]["scene"]["description"].as_str().is_some());
        assert!(export["inputSchema"]["properties"]["size"]["description"].as_str().is_some());

        let mut scene = Scene::new();
        let r = handle_tool_call(&mut scene, "eval", &json!({ "code": "a = box(2,2,2)" }));
        assert!(!r.is_error);

        // Whitespace-only topic behaves like absent topic (inspects scene).
        let insp = handle_tool_call(&mut scene, "inspect", &json!({ "topic": "   " }));
        assert!(!insp.is_error, "{}", insp.text);
        assert!(insp.text.contains("parts=1"), "{}", insp.text);

        // Unknown tool lists valid tool names.
        let bad = handle_tool_call(&mut scene, "nope", &json!({}));
        assert!(bad.is_error);
        assert!(bad.text.contains("eval, inspect, tx, export"), "{}", bad.text);

        // PNG export (single & scene) includes inline image/png base64 block.
        let tmp_dir = std::env::temp_dir().join(format!("forma-mcp-test-{}", std::process::id()));
        std::fs::create_dir_all(&tmp_dir).unwrap();
        for (fname, is_scene) in [("part.png", false), ("scene.png", true)] {
            let p = tmp_dir.join(fname);
            let res = handle_tool_call(
                &mut scene,
                "export",
                &json!({ "path": p.to_str().unwrap(), "size": 128, "scene": is_scene }),
            );
            let (content, is_err) = tool_call_content(res);
            assert!(!is_err, "{content:?}");
            assert_eq!(content.len(), 2, "expected text + image content blocks");
            assert_eq!(content[1]["type"], "image");
            assert_eq!(content[1]["mimeType"], "image/png");
            assert!(
                content[1]["data"].as_str().unwrap().starts_with("iVBORw"),
                "inline base64 must start with PNG magic"
            );
        }
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
