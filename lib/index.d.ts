export interface FormaObservation {
  ok: boolean;
  elapsed_ms: number;
  text: string;
  parts: Record<string, unknown>;
}

export interface FormaInvariants {
  verts: number;
  faces: number;
  watertight: boolean;
  non_manifold_edges: number;
  boundary_edges: number;
  genus: number;
  volume: number;
}

export interface EvalOptions {
  dialect?: "pipe" | "compact";
  strict?: boolean;
}

export interface ExportOptions extends EvalOptions {
  part?: string;
  size?: number;
}

export interface SpecOptions {
  dialect?: "pipe" | "compact";
  gbnf?: boolean;
}

export class FormaSession {
  eval(code: string, opts?: EvalOptions): FormaObservation;
  inspect(): FormaObservation;
  tx(action: "checkpoint" | "rollback" | "undo" | "reset", tag?: string): string;
  exportBytes(
    format: "glb" | "step" | "stp" | "3mf" | "stl" | "obj" | "svg" | "png",
    opts?: { part?: string; size?: number }
  ): Uint8Array;
  exportSceneBytes(): Uint8Array;
  invariants(part?: string): FormaInvariants;
  free(): void;
}

export interface FormaEngine {
  spec(opts?: SpecOptions): string;
  specTopic(topic: string): string;
  createSession(): FormaSession;
}

export function loadForma(wasmSource?: string | URL | Uint8Array | ArrayBuffer): Promise<FormaEngine>;
export function evalPipe(code: string, opts?: EvalOptions): Promise<FormaObservation>;
export function exportMesh(
  code: string,
  format?: "glb" | "step" | "stp" | "3mf" | "stl" | "obj" | "svg" | "png",
  opts?: ExportOptions
): Promise<Uint8Array>;
export function renderPng(code: string, size?: number, opts?: EvalOptions): Promise<Uint8Array>;
export function drawSvg(code: string, opts?: EvalOptions): Promise<string>;
export function getSpec(opts?: SpecOptions): Promise<string>;
export function getSpecTopic(topic: string): Promise<string>;
