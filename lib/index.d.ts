export type WasmSource =
  | WebAssembly.Module
  | WebAssembly.Instance
  | FormaEngine
  | ArrayBuffer
  | ArrayBufferView
  | Response
  | URL
  | string
  | Promise<
      | WebAssembly.Module
      | WebAssembly.Instance
      | FormaEngine
      | ArrayBuffer
      | ArrayBufferView
      | Response
      | URL
      | string
    >;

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

export interface LoadFormaOptions {
  /** Create a fresh WebAssembly.Instance instead of reusing the cached engine. */
  fresh?: boolean;
}

export interface EvalOptions {
  dialect?: "pipe" | "compact";
  strict?: boolean;
  /** Optional WASM module/bytes/Response/URL for edge & browser runtimes. */
  wasm?: WasmSource;
}

export interface ExportOptions extends EvalOptions {
  part?: string;
  size?: number;
}

export interface SpecOptions {
  dialect?: "pipe" | "compact";
  gbnf?: boolean;
  /** Optional WASM module/bytes/Response/URL for edge & browser runtimes. */
  wasm?: WasmSource;
}

export interface TopicOptions {
  /** Optional WASM module/bytes/Response/URL for edge & browser runtimes. */
  wasm?: WasmSource;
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

export class FormaEngine {
  constructor(instance: WebAssembly.Instance);
  spec(opts?: SpecOptions): string;
  specTopic(topic: string): string;
  createSession(): FormaSession;
}

export function loadForma(wasmSource?: WasmSource, opts?: LoadFormaOptions): Promise<FormaEngine>;
export function evalPipe(code: string, opts?: EvalOptions): Promise<FormaObservation>;
export function exportMesh(
  code: string,
  format?: "glb" | "step" | "stp" | "3mf" | "stl" | "obj" | "svg" | "png",
  opts?: ExportOptions
): Promise<Uint8Array>;
export function renderPng(code: string, size?: number, opts?: EvalOptions): Promise<Uint8Array>;
export function drawSvg(code: string, opts?: EvalOptions): Promise<string>;
export function getSpec(opts?: SpecOptions): Promise<string>;
export function getSpecTopic(topic: string, opts?: TopicOptions): Promise<string>;
