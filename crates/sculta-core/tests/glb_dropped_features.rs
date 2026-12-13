//! #471 direction 2: `load()` warns about GLB features the importer drops
//! (normal/occlusion/metallic-roughness maps, texture transforms, UV sets
//! beyond TEXCOORD_0, textures sampled from TEXCOORD_1+), and stays silent
//! for GLBs whose features are all kept.

use sculta_core::import::glb_dropped_features;
use sculta_core::Scene;
use serde_json::{json, Value};

fn glb_with_json(doc: &Value, bin: &[u8]) -> Vec<u8> {
    let mut json_bytes = serde_json::to_vec(doc).expect("test doc serializes");
    while json_bytes.len() % 4 != 0 {
        json_bytes.push(b' ');
    }
    let mut out = Vec::new();
    out.extend_from_slice(&0x4654_6C67u32.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&((12 + 8 + json_bytes.len() + 8 + bin.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
    out.extend_from_slice(&json_bytes);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E_4942u32.to_le_bytes());
    out.extend_from_slice(bin);
    out
}

#[test]
fn dropped_feature_scan_names_each_dropped_kind() {
    let doc = json!({
        "asset": {"version": "2.0"},
        "materials": [{
            "pbrMetallicRoughness": {
                "baseColorTexture": {"index": 0, "texCoord": 1},
                "metallicRoughnessTexture": {"index": 0}
            },
            "normalTexture": {"index": 0},
            "occlusionTexture": {"index": 0, "extensions": {"KHR_texture_transform": {"offset": [0, 0]}}}
        }],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "TEXCOORD_0": 1, "TEXCOORD_1": 2}}]}]
    });
    assert_eq!(
        glb_dropped_features(&glb_with_json(&doc, &[])),
        [
            "normal maps",
            "occlusion maps",
            "texture transforms",
            "metallic-roughness maps",
            "textures sampled from TEXCOORD_1+",
            "extra UV sets TEXCOORD_1+",
        ]
    );
}

#[test]
fn kept_features_and_invalid_bytes_scan_clean() {
    // Base/emissive textures on TEXCOORD_0 are kept as bytes: not dropped.
    let doc = json!({
        "asset": {"version": "2.0"},
        "materials": [{
            "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}},
            "emissiveTexture": {"index": 0, "texCoord": 0}
        }],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "TEXCOORD_0": 1}}]}]
    });
    assert!(glb_dropped_features(&glb_with_json(&doc, &[])).is_empty());
    assert!(glb_dropped_features(&[]).is_empty());
    assert!(glb_dropped_features(b"not a glb at all........").is_empty());
}

#[test]
fn scene_warning_reports_dropped_features_for_assets() {
    // A plain exported box GLB carries no textures: silent.
    let mut s = Scene::new();
    s.add_box("b", 1.0, 1.0, 1.0, sculta_core::math::Vec3::ZERO)
        .unwrap();
    let glb = s
        .export_mesh_bytes(s.get_part("b").unwrap(), "glb")
        .unwrap();
    s.insert_asset("plain.glb", glb.clone());
    assert_eq!(s.glb_dropped_feature_warning("plain.glb"), None);
    assert_eq!(s.glb_dropped_feature_warning("missing.txt"), None);

    // The same GLB with a normal map injected: named in the warning.
    let json_len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let mut doc: Value = serde_json::from_slice(&glb[20..20 + json_len]).unwrap();
    let bin_off = 20 + json_len;
    let bin_len = u32::from_le_bytes(glb[bin_off..bin_off + 4].try_into().unwrap()) as usize;
    let bin = &glb[bin_off + 8..bin_off + 8 + bin_len];
    if doc["materials"].is_null() {
        doc["materials"] = json!([{}]);
    }
    doc["materials"][0]["normalTexture"] = json!({"index": 0});
    doc["textures"] = json!([{"source": 0}]);
    doc["images"] = json!([{"bufferView": 0, "mimeType": "image/png"}]);
    s.insert_asset("dropped.glb", glb_with_json(&doc, bin));
    assert_eq!(
        s.glb_dropped_feature_warning("dropped.glb").as_deref(),
        Some("GLB features not kept on import: normal maps")
    );
}
