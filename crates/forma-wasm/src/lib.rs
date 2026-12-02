//! WebAssembly browser bindings for `forma` (build with `wasm-pack build --target web`).
//! Runs 100% client-side in <15 ms with zero GPU required!

use forma_core::Scene;
use forma_lang::{eval_script, Dialect};
use wasm_bindgen::prelude::*;

/// Evaluate a Forma-Pipe script and return the compact spatial/topological observation text.
#[wasm_bindgen]
pub fn eval_pipe_text(code: &str, strict: bool) -> Result<String, JsValue> {
    let mut scene = Scene::new();
    scene.strict_manifold = strict;
    eval_script(&mut scene, Dialect::Pipe, code)
        .map(|obs| obs.text)
        .map_err(|e| JsValue::from_str(&e))
}

/// Evaluate a Forma-Pipe script and render a 4-view studio PNG (bytes) directly in WebAssembly!
#[wasm_bindgen]
pub fn eval_pipe_png(code: &str, size: usize) -> Result<Vec<u8>, JsValue> {
    let mut scene = Scene::new();
    eval_script(&mut scene, Dialect::Pipe, code).map_err(|e| JsValue::from_str(&e))?;
    let mesh = scene.merged_mesh(None).map_err(|e| JsValue::from_str(&e.to_string()))?;
    forma_core::render::render_quad_png_bytes(&mesh, size).map_err(|e| JsValue::from_str(&e))
}
