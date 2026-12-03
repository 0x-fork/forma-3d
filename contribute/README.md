# Forma Contributor Blueprints & RFCs

This folder contains forward-looking architectural blueprints, design notes, and feasibility studies for features and opt-in addons planned around **Forma**.

Before starting work on any blueprint here, please read [`CONTRIBUTING.md`](../CONTRIBUTING.md) and [`ROADMAP.md`](../ROADMAP.md), then open a GitHub Issue (or small design-review PR) to align on scope before submitting large implementation PRs.

## Active Blueprints

| Document | Target | Status | Summary |
|---|---|---|---|
| [`forma-print.md`](forma-print.md) | Opt-in crate (`crates/forma-print`) | Blueprint / Help Wanted | 3D printing DFM engine (16+ FDM/SLA/SLS profiles), visual heatmaps, auto-orientation, slicer-native multi-color AMS/MMU `.3mf`, splitting & nesting, optional slicer CLI / LAN bridges. |
| [`forma-ue.md`](forma-ue.md) | Opt-in crate (`crates/forma-ue`) | Blueprint / Help Wanted | Unreal Engine 5 export addon: `UCX_`/`UBX_` QuickHull collision hulls, lightmap UV2 (`TEXCOORD_1`), auto `LOD0`–`LOD3`, pure-Rust `.usda` (OpenUSD) exporter. |
| [`craftsmanship.md`](craftsmanship.md) | Core (`forma-core` / `forma-lang`) | Blueprint / Help Wanted | Deterministic geometric critic (`--critique`), declarative `assert` spatial contracts, `def` macros + lazy stdlib, cutaway/wireframe preview modes, grazing-boolean diagnostics. |
| [`retopo.md`](retopo.md) | Opt-in crate (`crates/forma-retopo`) | Feasibility Note / Deferred | Curvature/field-aligned quad retopology (Instant Meshes–style 4-RoSy solver) as an optional addon without risking core watertight invariants. |

## Adding a New Proposal

If you want to propose a major feature or a new opt-in crate:

1. Copy the header metadata pattern used in the blueprints above (`Status`, `Target`, `Core Impact`, `Design Review`).
2. Explicitly state binary-size / WASM / MCP token impact and how strict manifold invariants (`WT=ok NM=0 B=0`) are preserved.
3. Open a PR adding your proposal to `contribute/` or start a GitHub Issue linking to your draft.
