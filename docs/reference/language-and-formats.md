# Language, units, and formats reference

Authoritative specification for Forma's two modeling dialects, semantic selectors, progressive topic extensions, unit system, and import/export formats (`v0.4.2`). For the exact live compiled prompt text, run `forma spec` or `npx forma-3d spec`.

## Coordinate system and evaluation rules

- **Axes**: Right-handed Z-up internally. `glTF` (`.glb`) export automatically converts to Y-up (`[x, z, -y]`).
- **Default unit**: `1.0` equals one meter (`Unit::Meter`) unless overridden by `units("...")`, native `--unit`, or HTTP `unit`.
- **Export target**: The last assigned or modified part exports by default unless a specific `part` or multi-node `scene` export is requested.
- **Transactional rollback**: Every `eval_script` call pushes an undo snapshot before execution and restores both geometry and `Scene.unit` if any statement fails or violates strict invariants.

## Dialects

| Dialect | CLI `--dialect` values | Structure | Formal grammar |
| --- | --- | --- | --- |
| `Forma-Pipe` (default) | `pipe`, `forma-pipe`, `a`, `default` | Expression pipeline: `name = prim \| op \| op` with multi-line `\|`, arithmetic (`+ - * / sqrt sin cos pi`), keyword arguments, and coordinate lists `at=[(x,y,z), ...]`. | `grammar/forma_pipe.gbnf` (`spec --gbnf`) |
| `Forma-DSL` (compact) | `compact`, `dsl`, `forma-dsl`, `b` | Line-oriented imperative statements (`new`, `add`, `sub`, `int`, `bev`, `shl`, `ext`, `ins`, `subdiv`, `mov`, `rot`, `scl`, `z0`, `mir`, `ckpt`, `rb`, `undo`, `units`). | Built-in EBNF (`spec --dialect compact`) |

## Core `Forma-Pipe` primitives

| Primitive | Signature | Notes |
| --- | --- | --- |
| `box` | `box(sx, sy, sz, at=, z0=)` | Centered at origin unless `at` or `z0` is given. |
| `cyl` | `cyl(r, h, segs=32, axis=z, at=, z0=)` | `segs=6` places vertices at `k * 60` degrees. |
| `cone` | `cone(r0, r1, h)` | Tapered frustum or cone when `r1=0`. |
| `sphere` | `sphere(r)` | Closed watertight UV/polyhedral sphere. |
| `torus` | `torus(R, r)` | Major radius `R`, minor tube radius `r`. |
| `revolve` | `revolve([(r, z), ...], segs=32)` | Lathe profile around Z; auto-closes to `r = 0`. |
| `arc_tube` | `arc_tube(center=(x, y, z), rx=, rz=, start=-90, end=90, r=0.08)` | Swept tube along an XZ elliptical arc (degrees). |
| `tube` | `tube([(x, y, z), ...], r=0.08)` | Circular tube along a 3D polyline or `bezier()`/`nurbs()` path. |
| `extrude2d` | `extrude2d([(x, y), ...], z0, z1, holes=)` | Watertight 2D polygon extrusion with optional inner hole loops. |
| `pipe` | `pipe(ro, ri, h)` | Hollow cylinder (outer radius `ro`, inner radius `ri`). |
| `loft` | `loft([(z, [(x, y), ...]), ...])` | Lofted solid between planar cross-sections at heights `z`. |
| `thread` | `thread(r0, r1, pitch, turns)` | Helical screw thread solid. |

## Core `Forma-Pipe` operators and queries

| Category | Operators |
| --- | --- |
| Booleans | `add(b, at=)`, `cut(b, at=)`, `intersect(b)` (`at` accepts `(x,y,z)` or `[(x,y,z), ...]`) |
| Patterns and symmetry | `mirror(x\|y\|z)`, `array(n, step)`, `radial(n, r=, axis=z)` |
| Topology modifiers | `shell(t, open_top=true)`, `subsurf(levels=1, crease=false)`, `bevel(edges, w, segs=1)`, `extrude(faces, d)`, `inset(faces, amt, depth=0)` |
| Transforms and placement | `move(x, y, z)`, `rot(rx, ry, rz)`, `scale(sx, sy, sz)`, `align(x\|y\|z, min\|center\|max, val)`, `on(base)`, `align_z0(z)` |
| Materials | `mat(name, color=(r, g, b), metallic=0.1, roughness=0.5)`, `color(r, g, b)` |
| Queries and units | `clearance(a, b)`, `section(part, z)`, `units("m\|cm\|mm\|um\|in\|ft")` |

## Semantic selectors

| Selector kind | Built-in selectors |
| --- | --- |
| Edge selectors (`bevel`) | `vertical`, `top_rim`, `bottom_rim`, `outer_rim`, `sharp`, `all` |
| Face selectors (`extrude`, `inset`) | `top`, `bottom`, `sides` |

## Progressive Tier-1 `spec_topic` domains

Query via `forma spec --topic <name>`, `npx forma-3d spec --topic <name>`, `getSpecTopic(name)`, or MCP `inspect({ topic })`.

| Topic | Aliases | Exposed operators / behavior |
| --- | --- | --- |
| `deform` | `deform` | `solidify(t, offset=-1.0, open_top=false)`, `deform("bend"\|"twist"\|"taper", axis=, angle=, factor=, subdivs=)`, `deform("curve", path=, axis=)` |
| `curves` | `curves` | `bezier([(x,y,z), ...], segs=24)`, `nurbs([(x,y,z), ...], degree=3, segs=32, weights=)`, `extrude2d(outer, z0, z1, holes=...)` |
| `uv` | `uv`, `normals` | `smooth(angle=35, weighted=true)`, `flat()`, `unwrap(angle=45, margin=0.01)`, `decimate(ratio=0.5, faces=)` |
| `remesh` | `remesh` | `remesh(voxel_size=0.08)`, `bisect(normal=(0,0,1), offset=0.0, clear_inner=false)`, `load("path.glb\|obj\|stl")` |
| `scene` | `scene` | Multi-object glTF 2.0 scene graph export (`--scene` in CLI, `scene: true` in MCP `export`, `exportSceneBytes()` in JS/TS). |

## Invariant metrics (`MeshInvariants`)

| Field | Observation key | Strict requirement |
| --- | --- | --- |
| `watertight` | `WT=ok` / `WT=OPEN` | Must be `true` (`boundary_edges == 0` and every undirected edge shared by 2 half-edges). |
| `non_manifold_edges` | `NM=0` | Must be `0`. |
| `boundary_edges` | `B=0` | Must be `0`. |
| `consistent_winding` | Included in `ok` | Opposite half-edge orientation across shared edges. |
| `nan_verts` | Included in `ok` | Must be `0` (all vertex coordinates finite). |
| `degenerate_faces` | Included in `ok` | Area below `1e-12` or fewer than 3 vertices. |
| `volume`, `surface_area` | `vol=...` | Positive volume; compactness `volume / surface_area^1.5 >= 1e-9` (`MIN_COMPACTNESS`). |
| `verts`, `faces`, `genus` | `V=`, `F=`, `g=` | Reported for every named part along with `bbox`, `size`, and `tags`. |

## Unit conversion table (`crates/forma-core/src/units.rs`)

| Symbol | Accepted aliases (case-insensitive) | Meters per unit | 3MF `model/@unit` |
| --- | --- | --- | --- |
| `um` | `micron`, `microns`, `micrometer`, `micrometers`, `micrometre`, `micrometres` | `1e-6` | `micron` |
| `mm` | `millimeter`, `millimeters`, `millimetre`, `millimetres` | `1e-3` | `millimeter` |
| `cm` | `centimeter`, `centimeters`, `centimetre`, `centimetres` | `1e-2` | `centimeter` |
| `m` (default) | `meter`, `meters`, `metre`, `metres` | `1.0` | `meter` |
| `in` | `inch`, `inches` | `0.0254` | `inch` |
| `ft` | `foot`, `feet` | `0.3048` | `foot` |

## Export and import formats

| Format | Extension | Direction | Unit handling | Axis / notes |
| --- | --- | --- | --- | --- |
| Binary glTF 2.0 | `.glb` | Import + Export | Scaled to meters (`meters_per_unit()`) | Y-up conversion, PBR materials, triplanar or LSCM UVs; supports multi-node `--scene` / `scene: true`. |
| STEP AP214 | `.step`, `.stp` | Export | Declares model unit in header | Faceted B-Rep solid for CAD interoperability. |
| 3D Manufacturing Format | `.3mf` | Export | Declares `model/@unit` | Ready for modern 3D-printing slicers. |
| Binary STL | `.stl` | Import + Export | Raw model units (format has no unit field) | Triangulated mesh. |
| Wavefront OBJ | `.obj` | Import + Export | Raw model units (format has no unit field) | Polygons/triangles. |
| PNG preview | `.png` | Export | Scale-invariant framed view | Pure-Rust software rasterizer (4-view `quad` default; single views on native CLI). |
| SVG blueprint | `.svg` | Export | Dimensioned in model units | 3-view orthographic engineering drawing. |
| Blender file | `.blend` | Export (native CLI only) | Inherits via bridge | Invokes local Blender (`BLENDER_BIN`). |
