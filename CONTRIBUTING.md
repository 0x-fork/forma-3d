# Contributing to Forma

Thanks for your interest in contributing to **Forma**!

Forma is a pure-Rust, headless 3D polyhedral modeling engine built for AI agents — shipping as a ~1.7–1.8 MB native CLI, a ~0.8 MB WebAssembly library (`forma-3d`), and a compact stdio MCP server (`forma-mcp`).

If you are an AI agent working in this repository, also read [`AGENTS.md`](AGENTS.md) and [`SKILL.md`](SKILL.md).

---

## Quick Start: Build & Test

Prerequisites: Rust stable toolchain (`edition = "2021"`). For WASM builds: `rustup target add wasm32-unknown-unknown` and Node.js `>= 18`.

```bash
# Run core workspace unit, integration, and fuzz-invariant tests
cargo test

# Build release native binaries (forma, forma-mcp)
cargo build --release

# Build optional headless HTTP server (excluded from default-members)
cargo build --release -p forma-server

# Build WASM bundle and run npm smoke tests
npm run build:wasm
npm test
```

---

## Workspace Layout

```text
crates/
├── forma-core/    # Polyhedral mesh kernel, CSG booleans, bevel/shell/subsurf/remesh/QEM,
│                  # UVs, spatial queries (clearance/section), zero-GPU renderer, import/export
├── forma-lang/    # Forma-Pipe & compact DSL parser/evaluator, transactional runner, GBNF spec
├── forma-cli/     # `forma` CLI binary (eval, render, draw, spec)
├── forma-mcp/     # `forma-mcp` stdio JSON-RPC 2.0 server (4 tools, <800 o200k tokens)
├── forma-wasm/    # WASM bindings powering the `forma-3d` npm package
└── forma-server/  # Opt-in headless HTTP/1.1 microservice (excluded from default-members)
```

Other key directories:
- [`grammar/`](grammar/) — GBNF grammar for constrained decoding (`forma_pipe.gbnf`).
- [`bin/`](bin/) & [`lib/`](lib/) — Node.js wrappers for `forma-3d` CLI, MCP, and ESM library.
- [`contribute/`](contribute/) — Forward-looking architectural blueprints, RFCs, and addon specs.
- [`docs/`](docs/) — Benchmark reports, architecture audits, and verification logs.

---

## Non-Negotiable Constraints

Forma's value comes from staying fast, tiny, deterministic, and strictly watertight. PRs must respect these constraints:

1. **Binary & WASM size budget:**
   - Core native `forma` binary stays around **~1.7–1.8 MB** (zero-dependency pure Rust; avoid heavy transitive crates).
   - Core `forma.wasm` stays around **~0.8 MB** (`--profile wasm-release`).
   - Heavy or domain-specific capabilities do **not** go into `default-members` — they ship as opt-in workspace crates (see [Core vs. Opt-In Crates](#core-vs-opt-in-crates)).
2. **MCP tool-schema budget (`< 800` `o200k` tokens):**
   - `forma-mcp` exposes 4 tools (`eval`, `inspect`, `tx`, `export`) currently totaling **789 `o200k` tokens**.
   - Do not inflate the core MCP tool schemas. Extended reference docs belong in lazy `inspect(topic=...)` or a separate opt-in MCP server (e.g., `forma-print --mcp`).
3. **Strict-by-default manifold invariants:**
   - `forma-cli` and `forma-mcp` default to `strict = true` (`--no-strict` / `strict: false` is explicit opt-out).
   - Under `strict`, every modified part must satisfy `WT=ok` (watertight), `CW=true` (consistent winding), `NM=0` (zero non-manifold edges), `B=0` (zero boundary edges), `NaN=0`, and non-negligible positive volume (scale-invariant check). Failed ops must roll back cleanly via transactional snapshots.
4. **Determinism & zero panics:**
   - Core ops must not panic or produce `NaN`s on adversarial inputs, and `.glb` export must remain deterministic.
   - Use `BTreeMap` / deterministic ordering rather than `HashMap` where output order is observable.
5. **Honest documentation:**
   - Never overclaim geometric capabilities (for example, `.step` export is a watertight planar-face ISO 10303-21 solid, not analytic NURBS).
6. **License:**
   - All contributions are licensed under `GPL-3.0-or-later` (see [`LICENSE`](LICENSE)).

---

## Core vs. Opt-In Crates (and Out-of-Scope Work)

| Tier | What Belongs Here | Impact on Core |
|---|---|---|
| **Core (`default-members`)** | Mesh kernel fixes, boolean/bevel/selector robustness, spatial queries, `Forma-Pipe` ergonomics, diagnostic/craftsmanship tooling, WASM/CLI/MCP parity | Must stay within native/WASM size & `<800`-token MCP budgets |
| **Opt-In Workspace Crates** | Domain-specific workflows built on `forma-core` (e.g. `forma-server`, [`forma-print`](contribute/forma-print.md), [`forma-ue`](contribute/forma-ue.md), [`forma-retopo`](contribute/retopo.md)) | Listed in `workspace.members`, **excluded** from `default-members` → `0 bytes` on core/WASM and `0 tokens` on core `forma-mcp` |
| **Separate Companion Apps / Addons** | Rigging/armatures, skinning, shape keys/morph targets, animation retargeting, high-to-low map baking, and full PBR/EEVEE-class headless rendering | Out of scope for core `forma`; planned as separate companion tooling that consumes Forma's `.glb`/mesh output |

---

## Design Review Before Large Changes

Before opening a multi-PR series or introducing a new surface (a `Forma-Pipe` op, a new file format, a new opt-in crate, or an MCP change):

1. Check [`ROADMAP.md`](ROADMAP.md) and [`contribute/`](contribute/README.md) to see if a blueprint already exists.
2. Open a GitHub Issue (or a short RFC markdown PR in `contribute/`) describing:
   - What problem it solves and whether it lives in core or an opt-in crate.
   - Public syntax / CLI / API shape and expected binary-size & token-budget impact.
   - Test and invariant verification plan.
3. Wait for maintainer sign-off on the design before sending implementation PRs. This avoids wasted work and keeps the codebase cohesive.

---

## Pull Request Checklist

- [ ] `cargo test` passes with zero warnings on touched crates.
- [ ] New geometric ops include unit/invariant tests in `crates/forma-core/tests/` verifying `WT=ok`, `NM=0`, `B=0`, and strict rollback behavior.
- [ ] Any `Forma-Pipe` syntax change updates `SPEC_PIPE`, `grammar/forma_pipe.gbnf`, `SKILL.md`, and `AGENTS.md` as appropriate.
- [ ] Core binary size, WASM size, and `forma-mcp` token budget are not regressed (run `npm run build:wasm && npm test` if touching core/lang/wasm).
- [ ] PR is focused on a single concern with a clear description and reproduction/verification notes.

---

## Where Help Is Wanted Most

See [`ROADMAP.md`](ROADMAP.md) and [`contribute/README.md`](contribute/README.md) for active blueprints and open items, especially:

- **Kernel & geometry hardening:** curved-tool boolean edge cases, bevel clamping, and fuzz-invariant coverage.
- **Craftsmanship & agent ergonomics:** deterministic geometric critic (`--critique`), declarative `assert` spatial contracts, `def` macros, and cutaway/wireframe preview modes ([`contribute/craftsmanship.md`](contribute/craftsmanship.md)).
- **Opt-in 3D printing addon (`forma-print`):** DFM checks, auto-orientation, multi-color AMS/MMU `.3mf` export ([`contribute/forma-print.md`](contribute/forma-print.md)).
- **Opt-in Unreal Engine / OpenUSD addon (`forma-ue`):** `UCX_`/`UBX_` collision hulls, lightmap UV2, LOD chains, pure-Rust `.usda` export ([`contribute/forma-ue.md`](contribute/forma-ue.md)).
