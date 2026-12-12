import { choice, expect, host, test } from "@anomaly/tear/mbt";
import { loadSculta, type ScultaSession } from "../lib/index.mjs";

type Action = { op: "load" | "import"; ext: string };
const script = host<ScultaSession, Action, string>({
  async open() { return (await loadSculta()).createSession(); },
  act(s, { op, ext }) {
    const name = "part." + ext;
    s.eval("plate = box(4,3,1)");
    s.insertAsset(name, s.exportBytes(ext === "glb" ? "glb" : "step"));
    try {
      const { copy } = s.eval(`copy = ${op}("${name}")`, { strict: true }).parts;
      return ext === "glb" && copy.watertight && Math.abs(copy.volume - 12) < 1e-5 ? "ok" : "unexpected load";
    } catch (error) {
      const message = String(error);
      if (!message.includes("unsupported import extension")) return message;
      if (ext === "igs") return message.includes("sculta-cad") ? "wrong hint" : "ok";
      const command = "sculta-cad import-step part." + ext.toLowerCase() + " --out part.glb";
      return message.includes(command) ? "ok" : "missing STEP conversion command";
    }
  },
  close: s => s.free(),
});

export default test<Action, undefined, { script: typeof script }>({
  id: "step-load-hint",
  hosts: { script },
  maxSteps: 1,
  choices: () => (["load", "import"] as const).flatMap(op =>
    ["step", "STP", "glb", "igs"].map(ext => choice<Action>({ op, ext }))),
  act(w, a) { w.hosts.script.send(a); },
  reply(_w, _event, result) { expect(result, "step-load-conversion").toEqual("ok"); },
});
