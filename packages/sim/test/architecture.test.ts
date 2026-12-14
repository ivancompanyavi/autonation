/**
 * Guards the split between simulation and graphics: packages/sim must stay pure and headless,
 * so the renderer can be replaced without losing any game behaviour.
 */
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const SRC = join(__dirname, '..', 'src');

describe('architecture', () => {
  it('the simulation imports nothing from rendering, the browser or the game package', () => {
    for (const file of readdirSync(SRC)) {
      const raw = readFileSync(join(SRC, file), 'utf8');
      // Ignore comments: only code counts.
      const text = raw.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/.*$/gm, '');
      const imports = [...text.matchAll(/from\s+['"]([^'"]+)['"]/g)].map((m) => m[1]!);
      for (const spec of imports) expect(spec.startsWith('./'), `${file} imports ${spec}`).toBe(true);
      expect(text, `${file} touches the DOM`).not.toMatch(/\b(window|document|localStorage)\./);
      expect(text, `${file} uses Math.random`).not.toMatch(/Math\.random/);
    }
  });
});
