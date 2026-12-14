/**
 * Guards the split between simulation and graphics: packages/sim must stay pure and headless,
 * so the renderer can be replaced without losing any game behaviour.
 */
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const SRC = join(__dirname, '..', 'src');

function sourceFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((f) => {
    const p = join(dir, f);
    return statSync(p).isDirectory() ? sourceFiles(p) : [p];
  });
}

describe('architecture', () => {
  it('the simulation imports nothing from rendering, the browser or the game package', () => {
    for (const path of sourceFiles(SRC)) {
      const file = relative(SRC, path);
      const raw = readFileSync(path, 'utf8');
      // Ignore comments: only code counts.
      const text = raw.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/.*$/gm, '');
      const imports = [...text.matchAll(/from\s+['"]([^'"]+)['"]/g)].map((m) => m[1]!);
      for (const spec of imports) {
        // Only relative imports that stay inside src: no packages, no game code.
        const inside = spec.startsWith('.') && !relative(SRC, resolve(dirname(path), spec)).startsWith('..');
        expect(inside, `${file} imports ${spec}`).toBe(true);
      }
      expect(text, `${file} touches the DOM`).not.toMatch(/\b(window|document|localStorage)\./);
      expect(text, `${file} uses Math.random`).not.toMatch(/Math\.random/);
    }
  });

  it('sees every module, including the stages folder', () => {
    const files = sourceFiles(SRC).map((p) => relative(SRC, p));
    expect(files).toContain(join('stages', 'machines.ts'));
  });
});
