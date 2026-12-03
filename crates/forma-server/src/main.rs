//! forma-server: Zero-dependency multi-threaded headless HTTP/1.1 3D microservice.
//!
//! Designed as a lightweight (~1.3 MB, <5 MB scratch container) drop-in runtime service
//! replacing heavy headless cloud Blender workers for procedural 3D synthesis and runtime
//! asset processing (import .glb/.obj/.stl -> decimate/transform/boolean -> export).
//!
//! Endpoints:
//!   GET  /health                              -> {"status":"ok","version":"...","workers":N}
//!   GET  /spec[?dialect=compact|gbnf=1|topic=] -> Forma-Pipe/DSL spec, topic spec, or GBNF grammar
//!   POST /v1/eval                             -> Evaluate Forma-Pipe with optional base64 `assets` and `unit` (default m)
//!   POST /v1/process                          -> Direct asset processor (import -> scale/center_z0/decimate -> export; optional `unit`)

use forma_core::{MeshInvariants, Scene};
use forma_lang::{eval_script, spec_topic, Dialect, SPEC_COMPACT, SPEC_PIPE, SPEC_PIPE_GBNF};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_BODY_BYTES: usize = 16 * 1024 * 1024; // 16 MB request cap
const MAX_HEADER_LINE_BYTES: usize = 16 * 1024; // 16 KB per HTTP request/header line

fn read_line_limited<R: BufRead>(reader: &mut R, buf: &mut String, max_bytes: usize) -> Result<usize, &'static str> {
    buf.clear();
    let mut total = 0usize;
    loop {
        let avail = match reader.fill_buf() {
            Ok(b) => b,
            Err(_) => return Err("read error"),
        };
        if avail.is_empty() {
            return Ok(total);
        }
        let nl_pos = avail.iter().position(|&b| b == b'\n');
        let take = nl_pos.map_or(avail.len(), |p| p + 1);
        if total + take > max_bytes {
            return Err("line too long");
        }
        let s = std::str::from_utf8(&avail[..take]).map_err(|_| "invalid utf-8 in header")?;
        buf.push_str(s);
        reader.consume(take);
        total += take;
        if nl_pos.is_some() {
            return Ok(total);
        }
    }
}

struct Config {
    bind: String,
    workers: usize,
}

fn parse_args() -> Config {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut bind = std::env::var("FORMA_BIND").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let default_workers = thread::available_parallelism()
        .map(|n| n.get().clamp(1, 8))
        .unwrap_or(4);
    let mut workers = std::env::var("FORMA_WORKERS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default_workers);

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--bind" | "-b" if i + 1 < args.len() => {
                bind = args[i + 1].clone();
                i += 2;
            }
            "--workers" | "-w" if i + 1 < args.len() => {
                workers = args[i + 1].parse().unwrap_or(default_workers).clamp(1, 64);
                i += 2;
            }
            "-h" | "--help" => {
                println!(
                    "forma-server {VERSION} — headless pure-Rust 3D HTTP microservice\n\
                     USAGE: forma-server [--bind 127.0.0.1:8080] [--workers 4]\n\
                     ENDPOINTS:\n\
                       GET  /health\n\
                       GET  /spec[?dialect=compact|gbnf=1|topic=deform|curves|uv|remesh|scene]\n\
                       POST /v1/eval\n\
                       POST /v1/process"
                );
                std::process::exit(0);
            }
            _ => i += 1,
        }
    }
    Config { bind, workers }
}

/// Minimal pure-Rust RFC 4648 base64 decoder (zero external crates).
fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            break;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return Err(format!("invalid base64 byte 0x{b:02x}")),
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

struct HttpResponse {
    status: u16,
    reason: &'static str,
    content_type: &'static str,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl HttpResponse {
    fn json(status: u16, reason: &'static str, val: Value) -> Self {
        Self {
            status,
            reason,
            content_type: "application/json; charset=utf-8",
            headers: Vec::new(),
            body: val.to_string().into_bytes(),
        }
    }

    fn text(status: u16, reason: &'static str, body: String) -> Self {
        Self {
            status,
            reason,
            content_type: "text/plain; charset=utf-8",
            headers: Vec::new(),
            body: body.into_bytes(),
        }
    }

    fn write_to(&self, stream: &mut TcpStream) {
        let mut head = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
            self.status,
            self.reason,
            self.content_type,
            self.body.len()
        );
        for (k, v) in &self.headers {
            head.push_str(&format!("{k}: {v}\r\n"));
        }
        head.push_str("\r\n");
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&self.body);
        let _ = stream.flush();
    }
}

fn content_type_for(fmt: &str) -> &'static str {
    match fmt {
        "glb" => "model/gltf-binary",
        "obj" => "text/plain; charset=utf-8",
        "stl" => "model/stl",
        "3mf" => "model/3mf",
        "step" | "stp" => "application/step",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

fn handle_eval(body: &[u8]) -> HttpResponse {
    let t0 = Instant::now();
    let req: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": format!("invalid JSON: {e}") })),
    };
    let Some(code) = req.get("code").and_then(|v| v.as_str()) else {
        return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": "missing 'code' string" }));
    };
    let strict = req.get("strict").and_then(|v| v.as_bool()).unwrap_or(true);
    let dialect_s = req.get("dialect").and_then(|v| v.as_str()).unwrap_or("pipe");
    let dialect = match Dialect::parse_name(dialect_s) {
        Ok(d) => d,
        Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
    };
    let format = req
        .get("format")
        .and_then(|v| v.as_str())
        .unwrap_or("json")
        .trim_start_matches('.')
        .to_lowercase();
    let size = req.get("size").and_then(|v| v.as_u64()).unwrap_or(512) as usize;
    let part = req.get("part").and_then(|v| v.as_str());

    let mut scene = Scene::new();
    scene.strict_manifold = strict;
    if let Some(u) = req.get("unit").and_then(|v| v.as_str()) {
        match forma_core::Unit::parse(u) {
            Ok(unit) => scene.unit = unit,
            Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
        }
    }
    scene.allow_fs_import = false; // Zero host filesystem access in multi-tenant server!
    scene.max_statements = 1_024;

    // Attach any uploaded in-memory base64 assets (for `load("item.glb")` inside scripts)
    if let Some(assets) = req.get("assets").and_then(|v| v.as_object()) {
        for (k, v) in assets {
            if let Some(b64) = v.as_str() {
                match base64_decode(b64) {
                    Ok(bytes) => scene.insert_asset(k.clone(), bytes),
                    Err(e) => {
                        return HttpResponse::json(
                            400,
                            "Bad Request",
                            json!({ "ok": false, "error": format!("asset '{k}' base64 decode: {e}") }),
                        )
                    }
                }
            }
        }
    }

    let obs = match eval_script(&mut scene, dialect, code) {
        Ok(o) => o,
        Err(e) => return HttpResponse::json(422, "Unprocessable Entity", json!({ "ok": false, "error": e })),
    };
    let ms = t0.elapsed().as_secs_f64() * 1000.0;

    if format == "text" {
        let mut resp = HttpResponse::text(200, "OK", obs.text);
        resp.headers.push(("X-Forma-Exec-Ms".into(), format!("{ms:.2}")));
        return resp;
    }
    if format == "json" {
        let mut resp = HttpResponse::json(200, "OK", json!({
            "ok": obs.ok,
            "elapsed_ms": (ms * 100.0).round() / 100.0,
            "text": obs.text,
            "parts": obs.parts,
            "diff": obs.diff,
            "warnings": obs.warnings,
        }));
        resp.headers.push(("X-Forma-Exec-Ms".into(), format!("{ms:.2}")));
        return resp;
    }

    let mesh = match scene.merged_mesh(part) {
        Ok(m) => m,
        Err(e) => return HttpResponse::json(422, "Unprocessable Entity", json!({ "ok": false, "error": e.to_string() })),
    };
    let inv = MeshInvariants::compute(&mesh);
    let out_bytes = match format.as_str() {
        "png" => forma_core::render::render_quad_png_bytes(&mesh, size),
        "svg" => forma_core::render::render_blueprint_svg_string_with_unit(&mesh, part.unwrap_or("FORMA PART"), scene.unit)
            .map(|s| s.into_bytes()),
        other => scene.export_mesh_bytes(&mesh, other),
    };
    match out_bytes {
        Ok(bytes) => HttpResponse {
            status: 200,
            reason: "OK",
            content_type: content_type_for(&format),
            headers: vec![
                ("X-Forma-Exec-Ms".into(), format!("{:.2}", t0.elapsed().as_secs_f64() * 1000.0)),
                ("X-Forma-Watertight".into(), inv.watertight.to_string()),
                ("X-Forma-NonManifold".into(), inv.non_manifold_edges.to_string()),
                ("X-Forma-Verts".into(), inv.verts.to_string()),
                ("X-Forma-Faces".into(), inv.faces.to_string()),
            ],
            body: bytes,
        },
        Err(e) => HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
    }
}

fn handle_process(body: &[u8]) -> HttpResponse {
    let t0 = Instant::now();
    let req: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": format!("invalid JSON: {e}") })),
    };
    let Some(b64) = req.get("asset_base64").and_then(|v| v.as_str()) else {
        return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": "missing 'asset_base64'" }));
    };
    let in_fmt = req.get("input_format").and_then(|v| v.as_str()).unwrap_or("glb");
    let out_fmt = req
        .get("output_format")
        .and_then(|v| v.as_str())
        .unwrap_or("glb")
        .trim_start_matches('.')
        .to_lowercase();
    let size = req.get("size").and_then(|v| v.as_u64()).unwrap_or(512) as usize;

    let raw = match base64_decode(b64) {
        Ok(b) => b,
        Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
    };
    let yup = req.get("yup").and_then(|v| v.as_bool());
    let mut mesh = match forma_core::import::import_mesh_bytes_with_opts(&raw, in_fmt, yup) {
        Ok(m) => m,
        Err(e) => return HttpResponse::json(422, "Unprocessable Entity", json!({ "ok": false, "error": e })),
    };

    if let Some(scale_val) = req.get("scale") {
        let scale_vec = if let Some(s) = scale_val.as_f64() {
            Some((s, s, s))
        } else if let Some(arr) = scale_val.as_array().filter(|a| a.len() == 3) {
            match (arr[0].as_f64(), arr[1].as_f64(), arr[2].as_f64()) {
                (Some(sx), Some(sy), Some(sz)) => Some((sx, sy, sz)),
                _ => None,
            }
        } else {
            None
        };
        let Some((sx, sy, sz)) = scale_vec else {
            return HttpResponse::json(
                400,
                "Bad Request",
                json!({ "ok": false, "error": "'scale' must be a non-zero number or 3-element array [sx, sy, sz]" }),
            );
        };
        if !sx.is_finite() || !sy.is_finite() || !sz.is_finite() || sx.abs() <= 1e-6 || sy.abs() <= 1e-6 || sz.abs() <= 1e-6 {
            return HttpResponse::json(
                400,
                "Bad Request",
                json!({ "ok": false, "error": "'scale' values must be finite and non-zero" }),
            );
        }
        mesh.scale(forma_core::math::Vec3::new(sx, sy, sz));
    }
    if req.get("center_z0").and_then(|v| v.as_bool()).unwrap_or(false) {
        let bb = mesh.aabb();
        let c = bb.center();
        mesh.translate(forma_core::math::Vec3::new(-c.x, -c.y, -bb.min.z));
    }
    let decimate_ratio = req.get("decimate").and_then(|v| v.as_f64());
    let target_faces = req.get("target_faces").and_then(|v| v.as_u64()).map(|n| n as usize);
    if decimate_ratio.is_some() || target_faces.is_some() {
        let ratio = decimate_ratio.unwrap_or(1.0);
        mesh = match forma_core::ops::decimate_mesh(&mesh, ratio, target_faces, 1) {
            Ok(m) => m,
            Err(e) => return HttpResponse::json(422, "Unprocessable Entity", json!({ "ok": false, "error": e })),
        };
    }

    let out_unit = match req.get("unit").and_then(|v| v.as_str()) {
        Some(u) => match forma_core::Unit::parse(u) {
            Ok(unit) => unit,
            Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
        },
        None => forma_core::Unit::default(),
    };
    let inv = MeshInvariants::compute(&mesh);
    let out_bytes = match out_fmt.as_str() {
        "png" => forma_core::render::render_quad_png_bytes(&mesh, size),
        "svg" => forma_core::render::render_blueprint_svg_string_with_unit(&mesh, "PROCESSED ITEM", out_unit)
            .map(|s| s.into_bytes()),
        other => forma_core::export::export_mesh_bytes_with_unit(&mesh, other, out_unit),
    };
    match out_bytes {
        Ok(bytes) => HttpResponse {
            status: 200,
            reason: "OK",
            content_type: content_type_for(&out_fmt),
            headers: vec![
                ("X-Forma-Exec-Ms".into(), format!("{:.2}", t0.elapsed().as_secs_f64() * 1000.0)),
                ("X-Forma-Watertight".into(), inv.watertight.to_string()),
                ("X-Forma-NonManifold".into(), inv.non_manifold_edges.to_string()),
                ("X-Forma-Verts".into(), inv.verts.to_string()),
                ("X-Forma-Faces".into(), inv.faces.to_string()),
            ],
            body: bytes,
        },
        Err(e) => HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
    }
}

fn handle_connection(mut stream: TcpStream, workers: usize) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut req_line = String::new();
    match read_line_limited(&mut reader, &mut req_line, MAX_HEADER_LINE_BYTES) {
        Ok(0) => return,
        Ok(_) => {}
        Err(reason) => {
            HttpResponse::json(400, "Bad Request", json!({ "error": reason })).write_to(&mut stream);
            return;
        }
    }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        HttpResponse::json(400, "Bad Request", json!({ "error": "malformed HTTP request" })).write_to(&mut stream);
        return;
    }
    let method = parts[0];
    let target = parts[1];
    let path = target.split('?').next().unwrap_or(target);

    let mut headers: HashMap<String, String> = HashMap::new();
    let mut header_lines = 0usize;
    loop {
        let mut line = String::new();
        match read_line_limited(&mut reader, &mut line, MAX_HEADER_LINE_BYTES) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => {
                HttpResponse::json(431, "Request Header Fields Too Large", json!({ "error": "header line exceeds limit" })).write_to(&mut stream);
                return;
            }
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        header_lines += 1;
        if header_lines > 128 {
            HttpResponse::json(431, "Request Header Fields Too Large", json!({ "error": "too many headers" })).write_to(&mut stream);
            return;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
        if headers.len() > 64 {
            HttpResponse::json(431, "Request Header Fields Too Large", json!({ "error": "too many headers" })).write_to(&mut stream);
            return;
        }
    }

    if headers
        .get("transfer-encoding")
        .is_some_and(|te| te.to_ascii_lowercase().contains("chunked"))
    {
        HttpResponse::json(501, "Not Implemented", json!({ "error": "chunked transfer-encoding not supported; send Content-Length" })).write_to(&mut stream);
        return;
    }

    let content_len: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if content_len > MAX_BODY_BYTES {
        HttpResponse::json(413, "Payload Too Large", json!({ "error": format!("payload exceeds {MAX_BODY_BYTES} bytes") })).write_to(&mut stream);
        return;
    }
    let mut body = vec![0u8; content_len];
    if content_len > 0 && reader.read_exact(&mut body).is_err() {
        HttpResponse::json(400, "Bad Request", json!({ "error": "incomplete request body" })).write_to(&mut stream);
        return;
    }

    let resp = catch_unwind(AssertUnwindSafe(|| match (method, path) {
        ("GET", "/health") => HttpResponse::json(200, "OK", json!({
            "status": "ok",
            "version": VERSION,
            "workers": workers,
        })),
        ("GET", "/spec") => {
            let query = target.split_once('?').map(|(_, q)| q).unwrap_or("");
            let topic_val = query.split('&').find_map(|kv| kv.strip_prefix("topic="));
            if let Some(topic) = topic_val.filter(|s| !s.is_empty()) {
                match spec_topic(topic) {
                    Ok(s) => HttpResponse::text(200, "OK", s.to_string()),
                    Err(e) => HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
                }
            } else if query.split('&').any(|kv| kv == "gbnf=1") {
                HttpResponse::text(200, "OK", SPEC_PIPE_GBNF.to_string())
            } else if query.split('&').any(|kv| kv == "dialect=compact") {
                HttpResponse::text(200, "OK", SPEC_COMPACT.to_string())
            } else {
                HttpResponse::text(200, "OK", SPEC_PIPE.to_string())
            }
        }
        ("POST", "/v1/eval") => handle_eval(&body),
        ("POST", "/v1/process") => handle_process(&body),
        _ => HttpResponse::json(404, "Not Found", json!({ "error": format!("unknown route {method} {target}") })),
    }))
    .unwrap_or_else(|_| HttpResponse::json(500, "Internal Server Error", json!({ "ok": false, "error": "internal worker panic recovered" })));

    resp.write_to(&mut stream);
}

fn main() {
    let cfg = parse_args();
    let listener = TcpListener::bind(&cfg.bind).unwrap_or_else(|e| {
        eprintln!("ERR: failed to bind {}: {e}", cfg.bind);
        std::process::exit(1);
    });
    eprintln!("forma-server {VERSION} listening on http://{} (workers={})", cfg.bind, cfg.workers);

    // Bounded worker pool using standard library channels (zero external crates)
    let (tx, rx) = mpsc::sync_channel::<TcpStream>(cfg.workers * 8);
    let rx = Arc::new(Mutex::new(rx));
    let n_workers = cfg.workers;
    for _ in 0..n_workers {
        let r = Arc::clone(&rx);
        thread::spawn(move || loop {
            let conn = {
                let guard = match r.lock() {
                    Ok(g) => g,
                    Err(_) => break,
                };
                match guard.recv() {
                    Ok(s) => s,
                    Err(_) => break,
                }
            };
            handle_connection(conn, n_workers);
        });
    }

    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                if let Err(mpsc::TrySendError::Full(mut s)) = tx.try_send(stream) {
                    HttpResponse::json(503, "Service Unavailable", json!({ "error": "worker queue saturated" }))
                        .write_to(&mut s);
                }
            }
            Err(e) => eprintln!("WARN: accept failed: {e}"),
        }
    }
}
