import { defineConfig } from 'vitest/config';

/** `npm run bench`: speed benchmarks, kept out of `npm test`. */
export default defineConfig({ test: { include: ['bench/**/*.bench.ts'], setupFiles: ['test/setup.ts'], testTimeout: 60_000, silent: false } });
