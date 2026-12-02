//! forma-lang: Dual notation parsers/evaluators for empirical LLM ablation.
//!
//! - Candidate A (`pipeline` / Forma-Pipe): In-distribution declarative/pipeline dialect
//!   (`name = prim(...) | op(...)`) with named keyword arguments and semantic selectors.
//! - Candidate B (`compact` / Forma-DSL): Compact EBNF-specified positional line-oriented DSL
//!   (`box f 4 2 .4` / `sub f cyl .5 1 @ ...`).

pub mod compact;
pub mod pipeline;

use forma_core::{Observation, Scene};
use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Pipe,
    Compact,
}

impl Dialect {
    pub fn parse_name(s: &str) -> Result<Self, String> {
        match s.to_lowercase().as_str() {
            "pipe" | "forma-pipe" | "a" | "default" => Ok(Self::Pipe),
            "compact" | "dsl" | "forma-dsl" | "b" => Ok(Self::Compact),
            _ => Err(format!("unknown dialect '{s}' (use 'pipe' or 'compact')")),
        }
    }
}

/// Evaluate a script in the chosen dialect against a Scene, returning a compact Observation.
/// On any error, the Scene is automatically rolled back to its pre-eval state (transactional!).
pub fn eval_script(scene: &mut Scene, dialect: Dialect, src: &str) -> Result<Observation, String> {
    #[cfg(not(target_arch = "wasm32"))]
    let t0 = Instant::now();
    let prev = {
        let mut map = BTreeMap::new();
        for name in scene.part_names() {
            if let Ok(m) = scene.get_part(&name) {
                map.insert(name, forma_core::MeshInvariants::compute(m));
            }
        }
        map
    };
    scene.take_notes();
    scene.push_undo();
    let res = match dialect {
        Dialect::Pipe => pipeline::eval_pipe(scene, src),
        Dialect::Compact => compact::eval_compact(scene, src),
    };
    match res {
        Ok(()) => {
            #[cfg(not(target_arch = "wasm32"))]
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            #[cfg(target_arch = "wasm32")]
            let ms = 0.0;
            Ok(scene.observe(ms, Some(&prev)))
        }
        Err(err) => {
            let _ = scene.undo();
            Err(err)
        }
    }
}

/// Formal GBNF grammar for zero-syntax-error constrained decoding (llama.cpp / XGrammar / vLLM).
pub const SPEC_PIPE_GBNF: &str = include_str!("../../../grammar/forma_pipe.gbnf");

/// Concise system prompt spec for Candidate A (Forma-Pipe), ~355 o200k tokens.
pub const SPEC_PIPE: &str = r#"Forma-Pipe (Z-up meters, watertight 3D):
`name = expr | op | op` (multi-line `|`, math `+ - * / sqrt sin cos pi`, last assigned part exports).
Primitives (`at=(x,y,z)` or `[(x,y,z),...]`; `z0=Z` sets bottom):
- `box(sx,sy,sz, at=, z0=)` | `cyl(r,h, segs=32, axis=z, at=, z0=)` (`segs=6`: verts k*60deg)
- `cone(r0,r1,h)` | `sphere(r)` | `torus(R,r)` | `revolve([(r,z),...], segs=32)` (auto-closes r=0)
- `arc_tube(center=(x,y,z), rx=, rz=, start=-90, end=90, r=0.08)` | `tube([(x,y,z),...], r=0.08)`
- `extrude2d([(x,y),...], z0, z1)` | `pipe(ro,ri,h)` | `loft([(z,[(x,y),...]),...])` | `thread(r0,r1,pitch,turns)`
Ops (`|` or `op(m,...)`; `add`/`cut` take `at=(x,y,z)` or `[...]`):
- `add(b, at=)` | `cut(b, at=)` | `intersect(b)` | `mirror(x|y|z)` | `shell(t, open_top=true)` | `subsurf(levels=1, crease=false)`
- `bevel(edges, w, segs=1)` (vertical|top_rim|bottom_rim|outer_rim|sharp|all) | `extrude(faces, d)` | `inset(faces, amt, depth=0)`
- `move(x,y,z)` | `rot(rx,ry,rz)` | `scale(sx,sy,sz)` | `align(x|y|z, min|center|max, val)` | `on(base)` | `align_z0(z)`
- `mat(name, color=(r,g,b), metallic=0.1, roughness=0.5)` | `color(r,g,b)` | `clearance(a,b)` | `section(p,z)`"#;

/// Concise system prompt spec + EBNF for Candidate B (Forma-DSL), ~330 o200k tokens.
pub const SPEC_COMPACT: &str = r#"Forma-DSL (Z-up meters, watertight 3D line DSL; last modified part exports):
EBNF:
  stmt := 'new' ID prim | ('add'|'sub'|'int') ID (ID|prim) ['@' x y z (',' x y z)*] | mod | tx
  prim := 'box' sx sy sz [opts] | 'cyl' r h [segs] [ax] [opts] | 'cone' r0 r1 h [segs] [ax] [opts]
        | 'sph' r [opts] | 'tor' R r [opts] | 'rev' segs r0,z0 r1,z1 ...
        | 'arc' cx cy cz rx rz a0 a1 r [segs] | 'tube' r x0,y0,z0 ... | 'ext2' z0 z1 x0,y0 ...
  opts := ('@' x y z | 'z0' z | 'ax' x|y|z | 'rot' rx ry rz)*
  mod  := 'bev' ID vertical|top_rim|bottom_rim|outer_rim|sharp|all w [segs]
        | 'shl' ID t [open|closed] | 'ext' ID top|bottom|sides d | 'ins' ID top|bottom a [d]
        | 'subdiv' ID n | 'mov'|'rot'|'scl' ID a b c | 'z0' ID z | 'mir' ID x|y|z
  tx   := 'ckpt' ID | 'rb' ID | 'undo'
Notes: centered unless `@ x y z` or `z0 z`. `cyl` 6 segs vertices at k*60deg. `rev` auto-closes to r=0. `arc` is XZ ellipse (deg)."#;
