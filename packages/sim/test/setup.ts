/** Loads the WebAssembly sim before any test runs (build it with `npm run build:wasm`). */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { initSimSync, syncStateWrites } from '../src/index';

const wasm = join(__dirname, '..', 'src', 'wasm', 'autonation_sim_wasm_bg.wasm');
let bytes: Buffer;
try {
  bytes = readFileSync(wasm);
} catch {
  throw new Error(`The Rust sim is not built: run \`npm run build:wasm\` first (missing ${wasm}).`);
}
initSimSync(bytes);
// Tests set up games by editing `sim.state`; send those edits to the sim.
syncStateWrites(true);
