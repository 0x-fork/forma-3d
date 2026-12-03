#!/usr/bin/env node
/**
 * forma-3d-mcp — Thin, minimal-schema stdio JSON-RPC 2.0 MCP server (4 tools, 789 o200k tokens).
 * Powered by Forma's bundled pure-Rust WebAssembly engine (zero external dependencies).
 */

import { createInterface } from "node:readline";
import { writeFile } from "node:fs/promises";
import { extname } from "node:path";
import { performance } from "node:perf_hooks";
import { loadForma } from "../lib/index.mjs";

const VERSION = "0.4.2";

function buildToolsSchema(specPipe) {
  return [
    {
      name: "eval",
      description: `Run transactional Forma-Pipe code (auto-rollback on error); returns compact bbox/vol/manifold diff.\n${specPipe}`,
      inputSchema: {
        type: "object",
        properties: {
          code: { type: "string" },
          strict: { type: "boolean" },
        },
        required: ["code"],
      },
    },
    {
      name: "inspect",
      description: "Scene invariants/tags, or domain spec if topic set.",
      inputSchema: {
        type: "object",
        properties: {
          topic: { type: "string" },
        },
      },
    },
    {
      name: "tx",
      description: "CoW snapshot control: checkpoint|rollback|undo|reset.",
      inputSchema: {
        type: "object",
        properties: {
          action: { type: "string", enum: ["checkpoint", "rollback", "undo", "reset"] },
          tag: { type: "string" },
        },
        required: ["action"],
      },
    },
    {
      name: "export",
      description: "Export to .glb/.step/.3mf/.stl/.obj/.svg or 2x2 studio preview .png.",
      inputSchema: {
        type: "object",
        properties: {
          path: { type: "string" },
          part: { type: "string" },
          scene: { type: "boolean" },
          size: { type: "integer" },
        },
        required: ["path"],
      },
    },
  ];
}

async function handleToolCall(engine, session, name, args) {
  try {
    if (name === "eval") {
      if (typeof args?.code !== "string") {
        return [true, "ERR: missing 'code' string"];
      }
      const t0 = performance.now();
      const strict = args.strict === undefined ? true : Boolean(args.strict);
      const obs = session.eval(args.code, { strict });
      const ms = performance.now() - t0;
      const text = obs.text.replace("[0.00ms]", `[${ms.toFixed(2)}ms]`);
      return [false, text];
    }
    if (name === "inspect") {
      if (typeof args?.topic === "string" && args.topic.trim().length > 0) {
        return [false, engine.specTopic(args.topic)];
      }
      const obs = session.inspect();
      return [false, obs.text];
    }
    if (name === "tx") {
      const action = typeof args?.action === "string" ? args.action : "";
      const tag = typeof args?.tag === "string" ? args.tag : "default";
      const msg = session.tx(action, tag);
      return [false, msg];
    }
    if (name === "export") {
      if (typeof args?.path !== "string") {
        return [true, "ERR: missing 'path'"];
      }
      const p = args.path;
      if (args.scene === true) {
        const bytes = session.exportSceneBytes();
        await writeFile(p, bytes);
        const partsCount = Object.keys(session.inspect().parts ?? {}).length;
        return [false, `OK exported multi-node scene '${p}' (${bytes.length} bytes, parts=${partsCount})`];
      }
      const part = typeof args.part === "string" ? args.part : "";
      const ext = extname(p).replace(/^\./, "").toLowerCase();
      const size = Number.isInteger(args.size) ? args.size : 512;
      const t0 = performance.now();
      const bytes = session.exportBytes(ext, { part, size });
      await writeFile(p, bytes);
      const ms = performance.now() - t0;
      if (ext === "png") {
        return [false, `OK rendered ${size}x${size} quad preview '${p}' [${ms.toFixed(2)}ms]`];
      }
      if (ext === "svg") {
        return [false, `OK drew engineering blueprint '${p}' [${ms.toFixed(2)}ms]`];
      }
      const inv = session.invariants(part);
      return [
        false,
        `OK exported '${p}' V=${inv.verts} F=${inv.faces} WT=${inv.watertight} NM=${inv.non_manifold_edges} vol=${Number(inv.volume).toFixed(3)}`,
      ];
    }
    return [true, `ERR: unknown tool '${name}'`];
  } catch (err) {
    return [true, `ERR: ${err instanceof Error ? err.message : String(err)}`];
  }
}

async function runServer() {
  const engine = await loadForma();
  const specPipe = engine.spec({ dialect: "pipe", gbnf: false });
  const tools = buildToolsSchema(specPipe);
  const session = engine.createSession();

  const rl = createInterface({ input: process.stdin, crlfDelay: Infinity });
  const send = (obj) => process.stdout.write(JSON.stringify(obj) + "\n");

  for await (const line of rl) {
    const trimmed = line.trim();
    if (!trimmed) continue;

    let req;
    try {
      req = JSON.parse(trimmed);
    } catch (err) {
      send({
        jsonrpc: "2.0",
        id: null,
        error: { code: -32700, message: `parse error: ${err.message}` },
      });
      continue;
    }

    if (req.id === undefined) continue;
    const { id, method } = req;

    if (method === "initialize") {
      send({
        jsonrpc: "2.0",
        id,
        result: {
          protocolVersion: "2024-11-05",
          capabilities: { tools: {} },
          serverInfo: { name: "forma-mcp", version: VERSION },
        },
      });
    } else if (method === "ping") {
      send({ jsonrpc: "2.0", id, result: {} });
    } else if (method === "tools/list") {
      send({ jsonrpc: "2.0", id, result: { tools } });
    } else if (method === "tools/call") {
      const name = req.params?.name ?? "";
      const args = req.params?.arguments ?? {};
      const [isError, text] = await handleToolCall(engine, session, name, args);
      send({
        jsonrpc: "2.0",
        id,
        result: {
          content: [{ type: "text", text }],
          isError,
        },
      });
    } else {
      send({
        jsonrpc: "2.0",
        id,
        error: { code: -32601, message: `method not found: ${method}` },
      });
    }
  }
  session.free();
}

runServer().catch((err) => {
  process.stderr.write(`ERR: ${err instanceof Error ? err.message : String(err)}\n`);
  process.exit(1);
});
