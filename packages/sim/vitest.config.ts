import { defineConfig } from 'vitest/config';

// The long games cross into the Rust sim every tick (and, in sync mode, copy the state back),
// so they take a few seconds on shared CI machines.
export default defineConfig({ test: { setupFiles: ['test/setup.ts'], include: ['test/**/*.test.ts'], testTimeout: 30_000 } });
