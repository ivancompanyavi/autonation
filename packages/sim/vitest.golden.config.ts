import { defineConfig } from 'vitest/config';

/** `npx vitest run --config vitest.golden.config.ts`: writes the golden trace fixtures for the Rust sim. */
export default defineConfig({ test: { include: ['golden/**/*.gen.ts'], testTimeout: 600_000 } });
