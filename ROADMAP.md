# Forma Roadmap

This roadmap tracks what works today in **Forma**, what is actively planned next, and where opt-in addons or separate companion apps fit into the ecosystem.

Looking to pick up a piece of work? Read [`CONTRIBUTING.md`](CONTRIBUTING.md) and browse the detailed blueprints in [`contribute/`](contribute/README.md).

---

## What Works Today (`v0.4.2`)

- **Core Polyhedral Kernel (`forma-core`):** Double-precision watertight manifold mesh kernel, BVH-localized booleans with automatic multi-hole batching, ring-preserving bevels, shell/solidify, crease-aware Catmull-Clark `subsurf`, Surface Nets voxel `remesh`, Link-Condition QEM `decimate`, `pipe`, `loft`, `sweep`, helical `thread`, `text3d`, and `pattern_linear`/`pattern_radial`.
- **Declarative Language (`forma-lang`):** `Forma-Pipe` with semantic selectors (`vertical`, `top_rim`, `bottom_rim`, `outer_rim`, `top`, `sides`), relational placement (`on`, `align`), exact `clearance()` and `section()` queries, transactional snapshots, and GBNF grammar for constrained decoding.
- **Strict-by-Default Validation:** `forma-cli` and `forma-mcp` default to `strict = true`, rejecting non-manifold, open-boundary, inconsistent-winding, `NaN`, or negligible-volume geometry and rolling back cleanly.
- **Zero-GPU Rendering & Blueprints:** Built-in 4-view (`Front / Right / Top / Iso`) studio PNG renderer (~4 ms) and dimensioned vector SVG blueprints (`forma draw`).
- **Import & Export:** Pure-Rust `.glb` (glTF 2.0 Y-up, PBR + LSCM/triplanar UVs), `.obj`, and `.stl` import; `.glb`, faceted ISO 10303-21 `.step`, `.3mf`, `.stl`, `.obj`, `.svg`, `.png`, and optional `.blend` export.
- **Distribution:** ~1.7–1.8 MB native CLI/MCP binaries, ~0.8 MB WASM npm package (`forma-3d`), and opt-in headless HTTP worker (`forma-server`).

---

## Planned — Core Engine

| Area | Goals | Blueprint / Details |
|---|---|---|
| **Kernel & Fuzz Hardening** | Expand `fuzz_invariants.rs` with curved tools (`cyl`/`cone`/`sphere`/`revolve`), tighten bevel XY clamping, add BVH self-intersection diagnostics, and surface actionable grazing-boolean hints. | Core (`forma-core`) |
| **Craftsmanship & Agent Piloting** | Deterministic geometric critic (`--critique`), declarative `assert` spatial contracts, pure parametric `def` macros + lazy stdlib (`inspect(topic="stdlib")`), and renderer `section`/`wire`/`scale` modes. | [`contribute/craftsmanship.md`](contribute/craftsmanship.md) |
| **Plugin CLI Dispatch** | Lightweight Git-style subcommand forwarding (`forma <addon> ...` → `forma-<addon>` on `$PATH`) so opt-in crates integrate seamlessly at `< 1 KB` core cost. | Shared across addons |

---

## Planned — Opt-In Workspace Addons (Zero Bloat on Core)

Opt-in addons live in `workspace.members` but stay excluded from `default-members`, adding **0 bytes** to core `forma`/`forma.wasm` and **0 tokens** to core `forma-mcp`.

| Addon Crate | Scope | Status | Blueprint |
|---|---|---|---|
| `forma-print` | 3D printing DFM audit (16+ FDM/SLA/SLS printer profiles), visual DFM heatmaps, auto-orientation, slicer-native multi-color AMS/MMU `.3mf` export, part splitting & plate nesting, optional slicer CLI / LAN bridges. | Blueprint ready — help wanted | [`contribute/forma-print.md`](contribute/forma-print.md) |
| `forma-ue` | Unreal Engine 5 pipeline: `UCX_`/`UBX_` QuickHull collision hulls, lightmap UV2 (`TEXCOORD_1`), auto `LOD0`–`LOD3`, pure-Rust `.usda` (OpenUSD) exporter, `SM_` hygiene. | Blueprint ready — help wanted | [`contribute/forma-ue.md`](contribute/forma-ue.md) |
| `forma-retopo` | Curvature/field-aligned quad retopology (Instant Meshes–style extrinsic 4-RoSy solver) for organic scan/sculpt cleanup without risking core watertight stability. | Feasibility note — deferred | [`contribute/retopo.md`](contribute/retopo.md) |

---

## Ecosystem / Separate Companion Apps (Out of Core Scope)

To keep Forma's modeling kernel lean, fast, and strictly watertight, the following areas are intentionally **outside core `forma`** and planned as separate companion apps or external addons that consume Forma's `.glb` / mesh exports:

- **Headless PBR / EEVEE-Class Renderer:** A dedicated headless rendering companion app inspired by Blender's renderer and EEVEE, built with the same agent-first philosophy as Forma (while Forma's built-in renderer stays a tiny, zero-GPU diagnostic previewer).
- **Character Rigging, Animation & Map Baking:** Armatures/skeletons, skin weights, shape keys (morph targets), animation clip retargeting, and high-to-low normal/roughness baking.

If you want to collaborate on a companion crate or interoperability contract (e.g., clean `.glb` handoff conventions between Forma and downstream rigging/rendering tools), open an issue to discuss!
