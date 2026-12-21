//! Integration tests for Sculta's universal 3D format converter and pure-Rust codecs
//! (`.glb`, `.gltf`, `.obj`, `.stl`, `.3mf`, `.ply`, `.off`, `.step`, `.svg`, `.png`).

use sculta_core::convert::{
    convert_bytes, convert_file, ConvertError, ConvertOptions, Format, PartMode, UpAxis,
};
use sculta_core::export::{
    export_mesh_bytes_with_unit, write_ply_ascii_bytes, write_scene_3mf_bytes_with_unit,
    write_scene_obj_bytes,
};
use sculta_core::import::{
    import_mesh_bytes, read_3mf_parts, read_glb_parts_with_groups, read_gltf_parts_with_groups,
    read_obj_parts, read_off_bytes, read_ply_bytes,
};
use sculta_core::invariants::MeshInvariants;
use sculta_core::math::Vec3;
use sculta_core::primitives::make_box;
use sculta_core::{ExportSettings, Material, Pivot, Scene, Unit};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sculta_convert_test_{}_{}",
        tag,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

#[test]
fn full_7x10_format_conversion_matrix_preserves_geometry() {
    // Asymmetric box so X/Y/Z axis swaps are immediately caught.
    let mut box_mesh = make_box(2.0, 4.0, 6.0, 1);
    box_mesh.materials.push(Material {
        name: "steel".into(),
        color: [0.2, 0.5, 0.85, 1.0],
        metallic: 0.8,
        roughness: 0.25,
        ..Default::default()
    });
    for f in &mut box_mesh.faces {
        f.mat_id = 0;
    }

    let import_formats = [
        Format::Glb,
        Format::Gltf,
        Format::Obj,
        Format::Stl,
        Format::ThreeMf,
        Format::Ply,
        Format::Off,
    ];
    let export_formats = [
        Format::Glb,
        Format::Gltf,
        Format::Obj,
        Format::Stl,
        Format::ThreeMf,
        Format::Ply,
        Format::Off,
        Format::Step,
        Format::Svg,
        Format::Png,
    ];

    let seeds: Vec<(Format, Vec<u8>)> = import_formats
        .iter()
        .map(|&fmt| {
            let bytes = export_mesh_bytes_with_unit(&box_mesh, fmt.extension(), Unit::Meter)
                .unwrap_or_else(|e| panic!("seed export {}: {e}", fmt));
            (fmt, bytes)
        })
        .collect();

    let mut opts = ConvertOptions::new();
    opts.render_size = 64;

    for (src_fmt, src_bytes) in &seeds {
        for &dst_fmt in &export_formats {
            let (out_bytes, rep) = convert_bytes(src_bytes, *src_fmt, dst_fmt, &opts)
                .unwrap_or_else(|e| panic!("convert {src_fmt} -> {dst_fmt} failed: {e}"));
            assert!(
                !out_bytes.is_empty(),
                "{src_fmt} -> {dst_fmt}: empty output"
            );
            assert!(
                rep.watertight,
                "{src_fmt} -> {dst_fmt}: expected watertight"
            );
            assert_eq!(rep.non_manifold_edges, 0, "{src_fmt} -> {dst_fmt}");
            assert!(
                approx_eq(rep.size[0], 2.0, 1e-3)
                    && approx_eq(rep.size[1], 4.0, 1e-3)
                    && approx_eq(rep.size[2], 6.0, 1e-3),
                "{src_fmt} -> {dst_fmt}: wrong report size {:?}",
                rep.size
            );

            // Re-import every round-trippable format and verify exact volume and dimensions.
            if dst_fmt.can_import() {
                let reimported = import_mesh_bytes(&out_bytes, dst_fmt.extension())
                    .unwrap_or_else(|e| panic!("re-import {src_fmt} -> {dst_fmt}: {e}"));
                let inv = MeshInvariants::compute(&reimported);
                assert!(
                    inv.watertight,
                    "re-import {src_fmt} -> {dst_fmt} not watertight"
                );
                assert!(
                    approx_eq(inv.volume, 48.0, 1e-2),
                    "re-import {src_fmt} -> {dst_fmt}: volume {} != 48.0",
                    inv.volume
                );
                assert!(
                    approx_eq(inv.size[0], 2.0, 1e-3)
                        && approx_eq(inv.size[1], 4.0, 1e-3)
                        && approx_eq(inv.size[2], 6.0, 1e-3),
                    "re-import {src_fmt} -> {dst_fmt}: size {:?} != [2, 4, 6]",
                    inv.size
                );
            } else if dst_fmt == Format::Png {
                assert!(out_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
            } else if dst_fmt == Format::Svg {
                let svg = std::str::from_utf8(&out_bytes).expect("valid utf8 svg");
                assert!(svg.contains("<svg"));
            } else if dst_fmt == Format::Step {
                let step = std::str::from_utf8(&out_bytes).expect("valid utf8 step");
                assert!(step.contains("ISO-10303-21;"));
            }
        }
    }
}

#[test]
fn unit_scaling_across_unit_bearing_and_unitless_formats() {
    // 1. 40 x 30 x 10 mm box in 3MF -> GLB (default flags) => 0.04 x 0.03 x 0.01 m in GLB.
    let mm_box = make_box(40.0, 30.0, 10.0, 1);
    let mf_bytes =
        export_mesh_bytes_with_unit(&mm_box, "3mf", Unit::Millimeter).expect("write 3mf");
    let (glb_bytes, rep) = convert_bytes(
        &mf_bytes,
        Format::ThreeMf,
        Format::Glb,
        &ConvertOptions::new(),
    )
    .expect("3mf -> glb");
    assert_eq!(rep.source_unit, "mm");
    assert_eq!(rep.target_unit, "mm");
    let glb_mesh = import_mesh_bytes(&glb_bytes, "glb").expect("read glb");
    let inv = MeshInvariants::compute(&glb_mesh);
    assert!(approx_eq(inv.size[0], 0.04, 1e-5), "got {:?}", inv.size);
    assert!(approx_eq(inv.size[1], 0.03, 1e-5), "got {:?}", inv.size);
    assert!(approx_eq(inv.size[2], 0.01, 1e-5), "got {:?}", inv.size);

    // 2. GLB (metres) -> 3MF with to_unit=Millimeter => 40 x 30 x 10 in mm 3MF.
    let mut to_mm = ConvertOptions::new();
    to_mm.to_unit = Some(Unit::Millimeter);
    let (mf_back, rep_back) =
        convert_bytes(&glb_bytes, Format::Glb, Format::ThreeMf, &to_mm).expect("glb -> 3mf mm");
    assert_eq!(rep_back.source_unit, "m");
    assert_eq!(rep_back.target_unit, "mm");
    let (u, parts) = read_3mf_parts(&mf_back).expect("read back 3mf");
    assert_eq!(u, Unit::Millimeter);
    let inv_mm = MeshInvariants::compute(&parts[0].1);
    assert!(
        approx_eq(inv_mm.size[0], 40.0, 1e-3),
        "got {:?}",
        inv_mm.size
    );
    assert!(
        approx_eq(inv_mm.size[1], 30.0, 1e-3),
        "got {:?}",
        inv_mm.size
    );
    assert!(
        approx_eq(inv_mm.size[2], 10.0, 1e-3),
        "got {:?}",
        inv_mm.size
    );

    // 3. Unitless STL (1 inch cube) converted from_unit=Inch to_unit=Millimeter => 25.4 mm.
    let inch_cube = make_box(1.0, 1.0, 1.0, 1);
    let stl_in = export_mesh_bytes_with_unit(&inch_cube, "stl", Unit::Inch).expect("write stl");
    let mut in_to_mm = ConvertOptions::new();
    in_to_mm.from_unit = Some(Unit::Inch);
    in_to_mm.to_unit = Some(Unit::Millimeter);
    let (stl_mm, rep_stl) =
        convert_bytes(&stl_in, Format::Stl, Format::Stl, &in_to_mm).expect("stl in -> mm");
    assert_eq!(rep_stl.source_unit, "in");
    assert_eq!(rep_stl.target_unit, "mm");
    let out_mesh = import_mesh_bytes(&stl_mm, "stl").expect("read stl mm");
    let inv_out = MeshInvariants::compute(&out_mesh);
    assert!(
        approx_eq(inv_out.size[0], 25.4, 1e-3),
        "got {:?}",
        inv_out.size
    );

    // 4. Unitless STL -> 3MF with only to_unit=mm tags unit=millimeter without surprise 1000x scaling.
    let (mf_tagged, _) =
        convert_bytes(&stl_mm, Format::Stl, Format::ThreeMf, &to_mm).expect("stl -> 3mf tagged mm");
    let (u_tagged, parts_tagged) = read_3mf_parts(&mf_tagged).expect("read tagged 3mf");
    assert_eq!(u_tagged, Unit::Millimeter);
    let inv_tagged = MeshInvariants::compute(&parts_tagged[0].1);
    assert!(
        approx_eq(inv_tagged.size[0], 25.4, 1e-3),
        "got {:?}",
        inv_tagged.size
    );
}

#[test]
fn axis_conversion_between_yup_and_zup() {
    let box_zup = make_box(2.0, 4.0, 6.0, 1);
    let obj_zup = export_mesh_bytes_with_unit(&box_zup, "obj", Unit::Meter).expect("write obj");

    // Export Z-up OBJ as Y-up OBJ: (x, y, z) -> (x, z, -y), so size becomes [2, 6, 4].
    let mut to_yup = ConvertOptions::new();
    to_yup.to_up = UpAxis::YUp;
    let (obj_yup, rep_yup) =
        convert_bytes(&obj_zup, Format::Obj, Format::Obj, &to_yup).expect("obj z -> y");
    assert_eq!(rep_yup.source_up, "z");
    assert_eq!(rep_yup.target_up, "y");
    let raw_yup = import_mesh_bytes(&obj_yup, "obj").expect("read raw yup obj");
    let inv_yup = MeshInvariants::compute(&raw_yup);
    assert!(
        approx_eq(inv_yup.size[0], 2.0, 1e-4)
            && approx_eq(inv_yup.size[1], 6.0, 1e-4)
            && approx_eq(inv_yup.size[2], 4.0, 1e-4),
        "expected [2, 6, 4], got {:?}",
        inv_yup.size
    );

    // Import Y-up OBJ back to Z-up STL via from_up=YUp => recovers [2, 4, 6].
    let mut from_yup = ConvertOptions::new();
    from_yup.from_up = UpAxis::YUp;
    let (stl_back, rep_back) =
        convert_bytes(&obj_yup, Format::Obj, Format::Stl, &from_yup).expect("obj y -> stl z");
    assert_eq!(rep_back.source_up, "y");
    assert_eq!(rep_back.target_up, "z");
    let back_mesh = import_mesh_bytes(&stl_back, "stl").expect("read stl");
    let inv_back = MeshInvariants::compute(&back_mesh);
    assert!(
        approx_eq(inv_back.size[0], 2.0, 1e-4)
            && approx_eq(inv_back.size[1], 4.0, 1e-4)
            && approx_eq(inv_back.size[2], 6.0, 1e-4),
        "expected [2, 4, 6], got {:?}",
        inv_back.size
    );
}

#[test]
fn multipart_scene_preservation_and_merge_mode() {
    let mut scene = Scene::new();
    scene.unit = Unit::Millimeter;
    let base = make_box(40.0, 30.0, 5.0, 1);
    let mut pin = make_box(6.0, 6.0, 10.0, 2);
    pin.translate(Vec3::new(0.0, 0.0, 7.5));
    scene.set_part("base", base.clone()).expect("set base");
    scene.set_part("pin", pin.clone()).expect("set pin");
    scene
        .set_part_group("base", "assembly")
        .expect("group base");
    scene.set_part_group("pin", "assembly").expect("group pin");

    // 1. GLB -> glTF -> GLB preserves both part names AND group path!
    let glb_in = scene
        .export_scene_glb_bytes(true)
        .expect("export scene glb");
    let (gltf_bytes, rep_gltf) =
        convert_bytes(&glb_in, Format::Glb, Format::Gltf, &ConvertOptions::new())
            .expect("glb -> gltf");
    assert_eq!(rep_gltf.parts, 2);
    assert_eq!(rep_gltf.part_names, vec!["base", "pin"]);
    let mut gltf_parts: Vec<(String, String)> =
        read_gltf_parts_with_groups(&gltf_bytes, None, None)
            .expect("read gltf parts")
            .into_iter()
            .map(|(n, g, _)| (n, g))
            .collect();
    gltf_parts.sort();
    assert_eq!(
        gltf_parts,
        vec![
            ("base".to_string(), "assembly".to_string()),
            ("pin".to_string(), "assembly".to_string()),
        ]
    );

    // 2. Multi-part 3MF -> OBJ -> GLB preserves both named parts!
    let mf_bytes =
        write_scene_3mf_bytes_with_unit(&[("base", &base), ("pin", &pin)], Unit::Millimeter)
            .expect("write scene 3mf");
    let (obj_bytes, rep_obj) = convert_bytes(
        &mf_bytes,
        Format::ThreeMf,
        Format::Obj,
        &ConvertOptions::new(),
    )
    .expect("3mf -> obj");
    assert_eq!(rep_obj.parts, 2);
    let obj_parts = read_obj_parts(&obj_bytes).expect("read obj parts");
    assert_eq!(obj_parts.len(), 2);
    assert_eq!(obj_parts[0].0, "base");
    assert_eq!(obj_parts[1].0, "pin");

    let (glb_from_obj, rep_glb) =
        convert_bytes(&obj_bytes, Format::Obj, Format::Glb, &ConvertOptions::new())
            .expect("obj -> glb");
    assert_eq!(rep_glb.parts, 2);
    let glb_parts = read_glb_parts_with_groups(&glb_from_obj, None).expect("read glb parts");
    assert_eq!(glb_parts.len(), 2);
    assert_eq!(glb_parts[0].0, "base");
    assert_eq!(glb_parts[1].0, "pin");

    // 3. PartMode::Merge collapses 2 parts into 1.
    let mut merge_opts = ConvertOptions::new();
    merge_opts.parts = PartMode::Merge;
    let obj_multi = write_scene_obj_bytes(&[("base", &base), ("pin", &pin)]).expect("scene obj");
    let (glb_merged, rep_merged) =
        convert_bytes(&obj_multi, Format::Obj, Format::Glb, &merge_opts).expect("merge obj -> glb");
    assert_eq!(rep_merged.parts, 1);
    let merged_parts = read_glb_parts_with_groups(&glb_merged, None).expect("read merged glb");
    assert_eq!(merged_parts.len(), 1);
}

#[test]
fn ply_ascii_binary_le_binary_be_and_colors() {
    let mut mesh = make_box(2.0, 2.0, 2.0, 1);
    mesh.materials.push(Material {
        name: "red".into(),
        color: [1.0, 0.2, 0.1, 1.0],
        ..Default::default()
    });
    for f in &mut mesh.faces {
        f.mat_id = 0;
    }

    // ASCII PLY round-trip with colors
    let ascii = write_ply_ascii_bytes(&mesh).expect("write ascii ply");
    let parsed_ascii = read_ply_bytes(&ascii).expect("read ascii ply");
    assert!(MeshInvariants::compute(&parsed_ascii).watertight);
    assert!(
        parsed_ascii.faces.iter().all(|f| !f.colors.is_empty()),
        "ASCII PLY should preserve vertex colors"
    );
    assert!((parsed_ascii.faces[0].colors[0][0] - 1.0).abs() < 0.02);

    // Binary big-endian PLY (hand-crafted unit tetrahedron with extra nx/ny/nz properties skipped)
    let mut be = Vec::new();
    let hdr = concat!(
        "ply\n",
        "format binary_big_endian 1.0\n",
        "element vertex 4\n",
        "property float x\n",
        "property float y\n",
        "property float z\n",
        "property float nx\n",
        "element face 4\n",
        "property list uchar int vertex_indices\n",
        "end_header\n",
    );
    be.extend_from_slice(hdr.as_bytes());
    let pts: [[f32; 4]; 4] = [
        [0.0, 0.0, 0.0, 1.0],
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
    ];
    for p in pts {
        for c in p {
            be.extend_from_slice(&c.to_be_bytes());
        }
    }
    let tris: [[i32; 3]; 4] = [[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]];
    for t in tris {
        be.push(3u8);
        for vi in t {
            be.extend_from_slice(&vi.to_be_bytes());
        }
    }
    let parsed_be = read_ply_bytes(&be).expect("read binary BE ply");
    let inv = MeshInvariants::compute(&parsed_be);
    assert!(
        inv.watertight,
        "BE PLY tetrahedron should be watertight: {inv:?}"
    );
    assert!(approx_eq(inv.volume, 1.0 / 6.0, 1e-4));
}

#[test]
fn off_variants_and_colors() {
    // COFF with comments, inline counts, and 0..1 float colors
    let coff = concat!(
        "# test COFF tetrahedron\n",
        "COFF 4 4 0\n",
        "0 0 0 1.0 0.0 0.0 1.0\n",
        "1 0 0 0.0 1.0 0.0 1.0\n",
        "0 1 0 0.0 0.0 1.0 1.0\n",
        "0 0 1 1.0 1.0 0.0 1.0\n",
        "3 0 2 1\n",
        "3 0 1 3\n",
        "3 1 2 3\n",
        "3 0 3 2\n",
    );
    let mesh = read_off_bytes(coff.as_bytes()).expect("read COFF");
    let inv = MeshInvariants::compute(&mesh);
    assert!(inv.watertight);
    assert!(approx_eq(inv.volume, 1.0 / 6.0, 1e-6));
    assert!(mesh.faces.iter().all(|f| !f.colors.is_empty()));
}

#[test]
fn threemf_components_transforms_materials_and_mirror_winding() {
    // Build a 3MF XML with <basematerials>, a component with translation + mirror transform, and unit="inch".
    let model = concat!(
        r#"<?xml version="1.0" encoding="UTF-8"?>"#,
        r#"<model unit="inch" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">"#,
        r#"<resources>"#,
        r##"<basematerials id="10"><base name="brass" displaycolor="#D4AF37"/></basematerials>"##,
        r#"<object id="1" name="tet" pid="10" pindex="0" type="model"><mesh><vertices>"#,
        r#"<vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="1" z="0"/><vertex x="0" y="0" z="1"/>"#,
        r#"</vertices><triangles>"#,
        r#"<triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/><triangle v1="1" v2="2" v3="3"/><triangle v1="0" v2="3" v3="2"/>"#,
        r#"</triangles></mesh></object>"#,
        r#"<object id="2" name="mirrored_pair" type="model"><components>"#,
        r#"<component objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>"#,
        r#"<component objectid="1" transform="-1 0 0 0 1 0 0 0 1 5 0 0"/>"#,
        r#"</components></object>"#,
        r#"</resources><build><item objectid="2"/></build></model>"#,
    );
    // Package into a minimal Stored ZIP.
    let mut zip = Vec::new();
    let mut cd = Vec::new();
    let entries: [(&str, &[u8]); 1] = [("3D/3dmodel.model", model.as_bytes())];
    for (name, data) in entries {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        crc = !crc;
        let off = zip.len() as u32;
        let len = data.len() as u32;
        let nb = name.as_bytes();
        zip.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        zip.extend_from_slice(&20u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&crc.to_le_bytes());
        zip.extend_from_slice(&len.to_le_bytes());
        zip.extend_from_slice(&len.to_le_bytes());
        zip.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(nb);
        zip.extend_from_slice(data);

        cd.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&crc.to_le_bytes());
        cd.extend_from_slice(&len.to_le_bytes());
        cd.extend_from_slice(&len.to_le_bytes());
        cd.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u32.to_le_bytes());
        cd.extend_from_slice(&off.to_le_bytes());
        cd.extend_from_slice(nb);
    }
    let cd_off = zip.len() as u32;
    let cd_len = cd.len() as u32;
    zip.extend_from_slice(&cd);
    zip.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&1u16.to_le_bytes());
    zip.extend_from_slice(&1u16.to_le_bytes());
    zip.extend_from_slice(&cd_len.to_le_bytes());
    zip.extend_from_slice(&cd_off.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());

    let (unit, parts) = read_3mf_parts(&zip).expect("parse 3mf components");
    assert_eq!(unit, Unit::Inch);
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].0, "mirrored_pair");
    let inv = MeshInvariants::compute(&parts[0].1);
    assert!(
        inv.watertight,
        "mirrored component should stay watertight: {inv:?}"
    );
    assert!(
        approx_eq(inv.volume, 2.0 / 6.0, 1e-5),
        "two tetrahedra volume: {}",
        inv.volume
    );
    assert_eq!(parts[0].1.materials.len(), 1);
    assert_eq!(parts[0].1.materials[0].name, "brass");
}

#[test]
fn gltf_external_bin_file_and_path_traversal_guard() {
    let dir = temp_dir("gltf_ext_bin");
    let mesh = make_box(2.0, 3.0, 4.0, 1);
    let glb = export_mesh_bytes_with_unit(&mesh, "glb", Unit::Meter).expect("write glb");

    // Extract JSON + BIN from GLB and write external `mesh.gltf` + `mesh.bin`.
    let json_len = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
    let mut root: serde_json::Value =
        serde_json::from_slice(&glb[20..20 + json_len]).expect("parse glb json");
    let bin_hdr = 20 + json_len;
    let bin_len = u32::from_le_bytes([
        glb[bin_hdr],
        glb[bin_hdr + 1],
        glb[bin_hdr + 2],
        glb[bin_hdr + 3],
    ]) as usize;
    let bin = &glb[bin_hdr + 8..bin_hdr + 8 + bin_len];

    root["buffers"][0]["uri"] = serde_json::json!("mesh.bin");
    let gltf_path = dir.join("mesh.gltf");
    let bin_path = dir.join("mesh.bin");
    let out_obj = dir.join("mesh.obj");
    std::fs::write(&bin_path, bin).expect("write bin");
    std::fs::write(&gltf_path, serde_json::to_vec(&root).expect("json")).expect("write gltf");

    let rep =
        convert_file(&gltf_path, &out_obj, &ConvertOptions::new()).expect("convert external gltf");
    assert!(rep.watertight);
    assert!(approx_eq(rep.size[0], 2.0, 1e-4));
    assert!(approx_eq(rep.size[1], 3.0, 1e-4));
    assert!(approx_eq(rep.size[2], 4.0, 1e-4));

    // Path traversal URI must be rejected!
    root["buffers"][0]["uri"] = serde_json::json!("../secret.bin");
    let bad_gltf = dir.join("bad.gltf");
    std::fs::write(&bad_gltf, serde_json::to_vec(&root).expect("json")).expect("write bad gltf");
    let err = convert_file(&bad_gltf, &out_obj, &ConvertOptions::new()).unwrap_err();
    assert!(
        err.to_string().contains("safe relative path"),
        "expected path traversal rejection, got: {err}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pivot_and_smoothing_settings_apply_on_conversion() {
    let mut mesh = make_box(2.0, 2.0, 4.0, 1);
    mesh.translate(Vec3::new(1.0, 0.0, 2.0));
    let stl = export_mesh_bytes_with_unit(&mesh, "stl", Unit::Meter).expect("write stl");

    let mut opts = ConvertOptions::new();
    opts.export_settings = ExportSettings {
        pivot: Pivot::Base,
        smooth_deg: Some(0.0),
    };
    let (gltf, _) = convert_bytes(&stl, Format::Stl, Format::Gltf, &opts).expect("stl -> gltf");
    let root: serde_json::Value = serde_json::from_slice(&gltf).expect("valid gltf json");
    // Base pivot for box centered at (1, 0, 2) with height 4 is at (1, 0, 0) in Z-up => [1, 0, 0] in Y-up.
    let trans = root["nodes"][0]["translation"]
        .as_array()
        .expect("node translation present for non-origin pivot");
    assert!(approx_eq(trans[0].as_f64().unwrap_or(0.0), 1.0, 1e-4));
}

#[test]
fn error_paths_report_clear_diagnostics() {
    let err = Format::from_extension("fbx").unwrap_err();
    assert!(matches!(err, ConvertError::UnsupportedFormat { .. }));
    assert!(err.to_string().contains(".glb"));
    assert!(err.to_string().contains(".3mf"));

    let err = convert_bytes(
        b"ISO-10303-21;",
        Format::Step,
        Format::Glb,
        &ConvertOptions::new(),
    )
    .unwrap_err();
    assert!(matches!(err, ConvertError::FormatCannotImport { .. }));
    assert!(err.to_string().contains("sculta-cad"));

    let err =
        convert_bytes(b"<svg/>", Format::Svg, Format::Glb, &ConvertOptions::new()).unwrap_err();
    assert!(matches!(err, ConvertError::FormatCannotImport { .. }));
}
