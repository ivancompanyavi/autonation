/**
 * Loads the Rust sim (crates/sim, built to WebAssembly by tools/build-sim-wasm.sh into ./wasm) and
 * calls into it. Every game rule runs there; this package only wraps it in a typed API.
 *
 * Call `initSim()` (browser) or `initSimSync(bytes)` (Node, tests) once before using the sim.
 */
import init, { callStatic, initSync, WasmFlowRates, WasmSim } from './wasm/autonation_sim_wasm.js';

let ready = false;

/** Load the WebAssembly sim in a browser (fetches the .wasm next to the module). */
export async function initSim(input?: Parameters<typeof init>[0]): Promise<void> {
  if (ready) return;
  await init(input === undefined ? undefined : { module_or_path: input });
  ready = true;
}

/** Load the WebAssembly sim from its bytes (Node and tests). */
export function initSimSync(bytes: ArrayBuffer | ArrayBufferView): void {
  if (ready) return;
  initSync({ module: bytes as never });
  ready = true;
}

export function simReady(): boolean {
  return ready;
}

/** Throws unless the sim is loaded. */
export function requireSim(): void {
  if (!ready) throw new Error('The sim is not loaded yet: call initSim() (or initSimSync) first.');
}

/** A query that needs no game. */
export function callRust<T>(name: string, ...args: unknown[]): T {
  requireSim();
  return JSON.parse(callStatic(name, JSON.stringify(args))) as T;
}

export function newWasmSim(make: () => WasmSim): WasmSim {
  requireSim();
  return make();
}

export { WasmFlowRates, WasmSim };
