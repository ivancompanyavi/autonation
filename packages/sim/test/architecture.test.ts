/**
 * Guards the split between simulation and graphics: packages/sim must stay pure and headless,
 * so the renderer can be replaced without losing any game behaviour.
 */
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const SRC = join(__dirname, '..', 'src');

/** TypeScript sources (the wasm build and generated data are not hand-written). */
function sourceFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((f) => {
    const p = join(dir, f);
    if (statSync(p).isDirectory()) return f === 'wasm' || f === 'generated' ? [] : sourceFiles(p);
    return p.endsWith('.ts') ? [p] : [];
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

  it('sees every module', () => {
    const files = sourceFiles(SRC).map((p) => relative(SRC, p));
    expect(files).toContain('sim.ts');
    expect(files).toContain('views.ts');
  });

  it('keeps the rules in the Rust sim: the TypeScript package only wraps it', () => {
    // The tick stages, actions and views run in crates/sim; this package must not grow them back.
    const files = sourceFiles(SRC).map((p) => relative(SRC, p)).sort();
    expect(files).toEqual(['config.ts', 'engine.ts', 'entities.ts', 'grid.ts', 'index.ts', 'sim.ts', 'types.ts', 'view-types.ts', 'views.ts']);
  });
});
