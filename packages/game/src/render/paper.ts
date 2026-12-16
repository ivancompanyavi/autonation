/** The drawing surface: a sheet of graph paper taped onto a kraft-cardboard desk. Built once as canvas textures. */
import Phaser from 'phaser';
import * as sk from './sketch';
import { CELL, HAND_FONT } from './style';

const RES = 2; // textures are drawn at 2× and tiled at 0.5 so they stay crisp when zoomed in

function noiseCanvas(scene: Phaser.Scene, key: string, size: number, base: [number, number, number], amp: number, fibres: number, grid: boolean, seed: number): void {
  if (scene.textures.exists(key)) return;
  const tex = scene.textures.createCanvas(key, size * RES, size * RES)!;
  const ctx = tex.getContext();
  const r = sk.rng(seed);
  const img = ctx.createImageData(size * RES, size * RES);
  // Value noise: a coarse random lattice, bilinearly smoothed, plus fine grain.
  const L = 16;
  const lat: number[] = [];
  for (let i = 0; i < L * L; i++) lat.push(r());
  const at = (x: number, y: number) => lat[((y % L) + L) % L * L + (((x % L) + L) % L)]!;
  const n = size * RES;
  for (let y = 0; y < n; y++)
    for (let x = 0; x < n; x++) {
      const fx = (x / n) * L, fy = (y / n) * L;
      const ix = Math.floor(fx), iy = Math.floor(fy);
      const tx = fx - ix, ty = fy - iy;
      const v = at(ix, iy) * (1 - tx) * (1 - ty) + at(ix + 1, iy) * tx * (1 - ty) + at(ix, iy + 1) * (1 - tx) * ty + at(ix + 1, iy + 1) * tx * ty;
      const d = (v - 0.5) * amp + (r() - 0.5) * amp * 0.7;
      const i = (y * n + x) * 4;
      img.data[i] = base[0] + d;
      img.data[i + 1] = base[1] + d;
      img.data[i + 2] = base[2] + d * 1.1;
      img.data[i + 3] = 255;
    }
  ctx.putImageData(img, 0, 0);
  // Fibres.
  for (let i = 0; i < fibres; i++) {
    const x = r() * n, y = r() * n, a = r() * Math.PI, l = (4 + r() * 14) * RES;
    ctx.strokeStyle = r() < 0.5 ? 'rgba(120,100,70,0.10)' : 'rgba(255,255,255,0.25)';
    ctx.lineWidth = RES * 0.6;
    ctx.beginPath();
    ctx.moveTo(x, y);
    ctx.quadraticCurveTo(x + Math.cos(a) * l * 0.5 + (r() - 0.5) * 4, y + Math.sin(a) * l * 0.5 + (r() - 0.5) * 4, x + Math.cos(a) * l, y + Math.sin(a) * l);
    ctx.stroke();
  }
  if (grid) {
    // Faint blue graph-paper grid, one square per cell, a slightly stronger line every 4 cells.
    for (let c = 0; c <= size / CELL; c++) {
      const p = c * CELL * RES + 0.5;
      const major = c % 4 === 0;
      ctx.strokeStyle = major ? 'rgba(90,140,200,0.34)' : 'rgba(90,140,200,0.2)';
      ctx.lineWidth = major ? RES * 0.9 : RES * 0.6;
      ctx.beginPath(); ctx.moveTo(p, 0); ctx.lineTo(p, n); ctx.stroke();
      ctx.beginPath(); ctx.moveTo(0, p); ctx.lineTo(n, p); ctx.stroke();
    }
  }
  tex.refresh();
}

export function drawPaper(scene: Phaser.Scene, w: number, h: number): void {
  noiseCanvas(scene, 'desk', 256, [196, 170, 128], 26, 260, false, 7);
  noiseCanvas(scene, 'paper', CELL * 8, [247, 241, 225], 9, 90, true, 3);
  // Only the parts of the desk and shadow that show are drawn: full-screen layers under the sheet
  // would be blended for nothing on every frame.
  const m = CELL * 10;
  const desk = (x: number, y: number, dw: number, dh: number) =>
    scene.add.tileSprite(x, y, dw, dh, 'desk').setOrigin(0).setTilePosition(x * RES, y * RES).setTileScale(1 / RES).setDepth(-20);
  desk(-m, -m, w + m * 2, m);
  desk(-m, h, w + m * 2, m);
  desk(-m, 0, m, h);
  desk(w, 0, m, h);
  const g = scene.add.graphics().setDepth(-15);
  for (let i = 1; i <= 5; i++) {
    const a = 0.07;
    g.fillStyle(0x3a2a15, a).fillRect(w, 4 + i, i + 2, h);
    g.fillStyle(0x3a2a15, a).fillRect(4 + i, h, w - 4, i + 3);
  }
  scene.add.tileSprite(0, 0, w, h, 'paper').setOrigin(0).setTileScale(1 / RES).setDepth(-14);
  // Masking tape on the corners.
  const tape = scene.add.graphics().setDepth(20);
  sk.tape(tape, 10, 10, 90, 26, -0.75, 1, 0.75);
  sk.tape(tape, w - 10, 10, 90, 26, 0.75, 2, 0.75);
  sk.tape(tape, 10, h - 10, 90, 26, 0.75, 3, 0.75);
  sk.tape(tape, w - 10, h - 10, 90, 26, -0.75, 4, 0.75);

  // Napkin-plan flavour: a pencilled title and a coffee ring. Decoration only, under everything.
  const deco = scene.add.graphics().setDepth(-12);
  scene.add
    .text(CELL * 1.2, CELL * 0.35, 'AI startup: master plan v7 (FINAL) (final2)', { fontFamily: HAND_FONT, fontSize: '30px', color: '#5a5650' })
    .setAlpha(0.55).setAngle(-1.2).setDepth(-12).setResolution(4);
  sk.line(deco, CELL * 1.2, CELL * 1.55, CELL * 14.5, CELL * 1.4, 41, { width: 1.4, color: 0x5a5650, alpha: 0.45, rough: 2 });
  const rx = CELL * 24, ry = CELL * 3.2;
  for (let i = 0; i < 3; i++) sk.ellipse(deco, rx, ry, 44 - i * 2.5, 42 - i * 2, 50 + i, { width: 3 - i, color: 0x8a5a2b, alpha: 0.16, passes: 1 });
  deco.fillStyle(0x8a5a2b, 0.04).fillCircle(rx, ry, 42);
}
