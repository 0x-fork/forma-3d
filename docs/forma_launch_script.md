# FORMA LAUNCH VIDEO — Simple Production Script
**Title:** *Forma: The 1.1 MB 3D Engine Built for AI Agents (89× Faster Than Blender)*  
**Runtime:** `~2:15` (`~365` words · 6 beats @ ~145 WPM · directly matches `forma_launch_cues.json` for `conductor/tutorials`)  
**Voice:** ElevenLabs v4 (`george`) — crisp, confident, fast-paced product launch cadence  

---

## Beat 01 — The Hook (`0:00 – 0:22`) · `forma_c01`
**Visual:** Split dark canvas. Left: fast-scrolling 60-line Blender `bpy` Python script (`bmesh`, `ops`, `modifiers`, fragile index loops) + `953 MB` / `1,307 ms` / `2,000+ tokens` red counters ticking up. Right: broken mesh flashing red non-manifold edges (`NM=22`, `WT=FALSE`).

> **VO:** "Ask an AI model to build a simple 3D part in Blender, and watch what happens. It writes sixty lines of fragile Python... guesses integer vertex indices... launches a nine-hundred-megabyte desktop app... burns two thousand tokens... and half the time hands you a broken mesh with holes in it. Why? Because Blender was designed for human hands and eyeballs—not for language models."

---

## Beat 02 — Introducing Forma (`0:22 – 0:48`) · `forma_c02`
**Visual:** Clean wipe into bright drafting grid. **`FORMA`** wordmark snaps in with 3 crisp pills: `1.1 MB BINARY` · `PURE RUST` · `ZERO GPU`. Below: live 4-line `Forma-Pipe` snippet types in on the left while the 3D steel 5-hole flange snaps cleanly into view on the right (`WT=OK`):
```forma
flange = box(4, 2, 0.4)
  | mat("steel", color=(0.55, 0.68, 0.85), metallic=0.9, roughness=0.25)
  | cut(cyl(0.5, 1))
  | cut(cyl(0.25, 1), at=[(-1.4,-0.5,0), (-1.4,0.5,0), (1.4,-0.5,0), (1.4,0.5,0)])
```

> **VO:** "Meet Forma. A clean-room, pure-Rust 3D B-rep modeling engine built from first principles for AI agents. The entire static binary—engine, CLI, MCP server, and built-in studio renderer—is one-point-one megabytes. No GPU. No GUI. No giant runtime. Instead of sixty lines of imperative boilerplate, an agent writes four lines of declarative pipe code: start with a box, bevel the vertical edges, shell it hollow, and cut five holes in a single pass."

---

## Beat 03 — Semantic Superpowers (`0:48 – 1:12`) · `forma_c03`
**Visual:** Quick montage of highlighted semantic edges (`top_rim`, `vertical`, `sides`) glowing on a hex nut & enclosure, followed by the compact ~100-token terminal diff card (`OK [6.9ms] WT=ok NM=0 vol=2.576 | section loops=6 area=6.44`) and the crisp **4-view shaded PNG** (`F / R / T / ISO`) popping in with a `3.9 ms` badge.

> **VO:** "Forma replaces brittle index math with semantic selectors like top rim, vertical, and sides. Every operation is transactional—if anything goes non-manifold, it rolls back automatically. And after every step, Forma replies with a tiny hundred-token spatial diff: exact bounding box, volume, watertight check, clearance, cross-section loops, and even a four-view shaded preview rendered in four milliseconds."

---

## Beat 04 — The Benchmark Gains (`1:12 – 1:40`) · `forma_c04`
**Visual:** Animated Tufte-style horizontal bar chart & Pareto scatter plot comparing **Stock Blender 5.3 (`bpy`)** vs **`Forma`** across **12 models / 10 labs**:
- **Completion Tokens:** `3.5× – 15.5×` fewer tokens
- **API Cost (USD):** up to `9.7×` cheaper (`$0.13` vs `$1.29` at high reasoning)
- **Pass Rate:** `95.5% – 100%` Pass@2/3 (vs `79% – 83%` on `bpy`)
- **Spotlight Callout:** `Claude Haiku 5.5` Pass@1 jumps `50% → 100% (6/6)` on v0.2!

> **VO:** "We benchmarked Forma head-to-head against stock headless Blender across twelve late-twenty-twenty-six models from ten labs—including Claude, Gemini, GPT, Qwen, DeepSeek, Grok, and GLM—verified independently with volumetric IoU and real slicer checks. Every single model won. Across the board, Forma cut completion tokens by three-point-five to fifteen times, slashed API cost by up to nine times, and pushed accuracy to ninety-five to one hundred percent—even doubling small models like Claude Haiku from fifty percent to one hundred percent one-shot."

---

## Beat 05 — Ultimate Speed (`1:40 – 2:00`) · `forma_c05`
**Visual:** Log-scale bar wipe showing kernel & end-to-end latency collapsing:
- Blender 5.3 headless: **`1,307 ms` · `223 MB RAM` · `953 MB install`**
- Forma v0.2: **`14.7 ms` (`89× faster`) · `2.16 MB RAM` (`103× less`) · `1.1 MB` (`866× smaller`)**
- Export format pills lock in: `.GLB (PBR + UVs)` · `.STL` · `.OBJ` · `.BLEND` · `.PNG`.

> **VO:** "And it is absurdly fast. With a BVH-localized Möller-guarded boolean kernel, batch CSG, and zero-HashMap geometry passes, Forma executes and exports a full watertight GLB in fourteen milliseconds—nearly ninety times faster than headless Blender, using one hundred times less RAM. Every mesh exports cleanly to GLB with PBR materials and UVs, STL, OBJ, or straight into Blender."

---

## Beat 06 — Outro & Call to Action (`2:00 – 2:15`) · `forma_c06`
**Visual:** Clean dark-to-dawn finale card showing 3 integration pills:
- `CLI` (`forma eval --strict --out part.glb`)
- `MCP` (`forma-mcp · 776 tokens`)
- `GBNF` (`forma spec --gbnf · 0% syntax errors`)  
Closing tagline: **`FORMA — 1.1 MB · 14 ms · Watertight 3D for AI.`**

> **VO:** "Plug Forma into any agent in seconds—over Unix pipes, via our seven-hundred-seventy-six-token MCP server, or locked to zero syntax errors with our formal GBNF grammar. One megabyte. Fourteen milliseconds. Watertight 3D, built for AI. Try Forma today."
