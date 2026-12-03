#!/usr/bin/env node
/**
 * forma-3d CLI — cross-platform pure-WASM headless 3D polyhedral modeling engine.
 * Supports: eval, render, draw, spec, mcp, version, --help
 */

import { readFile, writeFile } from "node:fs/promises";
import { extname } from "node:path";
import { performance } from "node:perf_hooks";
import { loadForma } from "../lib/index.mjs";

const VERSION = "0.4.2";

function printHelp() {
  process.stdout.write(
    `forma ${VERSION} (WASM) — pure-Rust headless 3D polyhedral modeling engine for AI agents\n\n` +
      `USAGE:\n` +
      `  forma-3d eval [--dialect pipe|compact] [--strict|--no-strict] [--json] [--scene] [--out path.(glb|obj|stl|3mf|step)] [--render preview.png] [--draw blueprint.svg] [file|-]\n` +
      `  forma-3d render [--size 512] --out preview.png [file|-]\n` +
      `  forma-3d draw --out blueprint.svg [file|-]\n` +
      `  forma-3d spec [--dialect pipe|compact] [--topic TOPIC] [--gbnf]\n` +
      `  forma-3d mcp\n` +
      `  forma-3d --version\n`
  );
}

async function readStdin() {
  const chunks = [];
  for await (const chunk of process.stdin) {
    chunks.push(typeof chunk === "string" ? Buffer.from(chunk) : chunk);
  }
  return Buffer.concat(chunks).toString("utf-8");
}

async function main() {
  const args = process.argv.slice(2);
  if (args.length === 0 || args[0] === "-h" || args[0] === "--help" || args[0] === "help") {
    printHelp();
    return;
  }

  const cmd = args[0];
  if (cmd === "version" || cmd === "--version" || cmd === "-V") {
    process.stdout.write(`forma ${VERSION}\n`);
    return;
  }

  if (cmd === "mcp") {
    await import("./forma-mcp.mjs");
    return;
  }

  const engine = await loadForma();

  if (cmd === "spec") {
    let dialect = "pipe";
    let gbnf = false;
    let topic = null;
    for (let i = 1; i < args.length; i++) {
      if ((args[i] === "--dialect" || args[i] === "-d") && i + 1 < args.length) {
        dialect = args[++i];
      } else if ((args[i] === "--topic" || args[i] === "-t") && i + 1 < args.length) {
        topic = args[++i];
      } else if (args[i] === "--gbnf") {
        gbnf = true;
      } else if (!args[i].startsWith("-") && topic === null) {
        topic = args[i];
      }
    }
    const out = topic !== null ? engine.specTopic(topic) : engine.spec({ dialect, gbnf });
    process.stdout.write(out + "\n");
    return;
  }

  if (cmd !== "eval" && cmd !== "render" && cmd !== "draw") {
    process.stderr.write(`ERR: unknown subcommand '${cmd}'. Run 'forma-3d --help'.\n`);
    process.exit(2);
  }

  let dialect = "pipe";
  let strict = true;
  let asJson = false;
  let exportScene = false;
  let outPath = null;
  let renderPath = null;
  let drawPath = null;
  let renderSize = 512;
  let inFile = null;

  for (let i = 1; i < args.length; i++) {
    const a = args[i];
    if (a === "--dialect" || a === "-d") {
      dialect = args[++i];
    } else if (a === "--out" || a === "-o") {
      const p = args[++i];
      if (cmd === "render") renderPath = p;
      else if (cmd === "draw") drawPath = p;
      else outPath = p;
    } else if (a === "--render") {
      renderPath = args[++i];
    } else if (a === "--draw") {
      drawPath = args[++i];
    } else if (a === "--size") {
      const parsed = Number.parseInt(args[++i], 10);
      if (!Number.isFinite(parsed) || parsed <= 0) {
        process.stderr.write("ERR: --size requires a positive integer\n");
        process.exit(2);
      }
      renderSize = parsed;
    } else if (a === "--strict") {
      strict = true;
    } else if (a === "--no-strict") {
      strict = false;
    } else if (a === "--json") {
      asJson = true;
    } else if (a === "--scene") {
      exportScene = true;
    } else {
      inFile = a;
    }
  }

  const src = !inFile || inFile === "-" ? await readStdin() : await readFile(inFile, "utf-8");
  const session = engine.createSession();
  const t0 = performance.now();
  try {
    const obs = session.eval(src, { dialect, strict });
    const ms = performance.now() - t0;
    obs.elapsed_ms = Number(ms.toFixed(2));
    obs.text = obs.text.replace("[0.00ms]", `[${ms.toFixed(2)}ms]`);

    if (outPath) {
      const bytes = exportScene
        ? session.exportSceneBytes()
        : session.exportBytes(extname(outPath).replace(/^\./, "").toLowerCase());
      await writeFile(outPath, bytes);
    }
    if (renderPath) {
      const bytes = session.exportBytes("png", { size: renderSize });
      await writeFile(renderPath, bytes);
    }
    if (drawPath) {
      const bytes = session.exportBytes("svg");
      await writeFile(drawPath, bytes);
    }

    if (asJson) {
      process.stdout.write(JSON.stringify(obs) + "\n");
    } else {
      process.stdout.write(obs.text + "\n");
    }
    if (strict && !obs.ok) {
      process.exit(3);
    }
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    if (asJson) {
      process.stdout.write(JSON.stringify({ ok: false, error: msg }) + "\n");
    } else {
      process.stderr.write(`ERR: ${msg}\n`);
    }
    process.exit(1);
  } finally {
    session.free();
  }
}

main().catch((err) => {
  process.stderr.write(`ERR: ${err instanceof Error ? err.message : String(err)}\n`);
  process.exit(1);
});
