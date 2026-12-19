// Records the scripted demo (?demo=1) frame by frame and encodes an MP4 with ffmpeg.
// The client only moves time on when this script allows the next frame, so the video
// is a smooth 30 fps even when the browser renders slowly in software.
// Usage: node tools/record-demo.mjs <dist dir> <out.mp4> [frames]
import { createRequire } from 'node:module';
const { chromium } = createRequire(import.meta.url)('playwright');
import { createServer } from 'node:http';
import { readFile, mkdtemp, rm } from 'node:fs/promises';
import { execFileSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { extname, join, resolve } from 'node:path';

const [dist = 'dist', out = 'demo.mp4', framesArg = '900'] = process.argv.slice(2);
const FRAMES = Number(framesArg);
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };

const root = resolve(dist);
const server = createServer(async (req, res) => {
  const path = join(root, decodeURIComponent(new URL(req.url, 'http://x').pathname));
  try {
    const body = await readFile(path.endsWith('/') ? join(path, 'index.html') : path);
    res.writeHead(200, { 'content-type': TYPES[extname(path)] ?? 'application/octet-stream' });
    res.end(body);
  } catch {
    res.writeHead(404).end();
  }
}).listen(0);

const dir = await mkdtemp(join(tmpdir(), 'demo-frames-'));
const browser = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
page.on('pageerror', (e) => console.error('page error:', String(e)));
await page.goto(`http://localhost:${server.address().port}/index.html?demo=1`);
await page.waitForSelector('canvas');
await page.waitForTimeout(15_000); // let the wasm start and the scene spawn
const started = Date.now();
for (let n = 1; n <= FRAMES; n++) {
  await page.evaluate((k) => (window.__demoAllow = k), n);
  await page.waitForFunction((k) => document.title === `frame:${k}`, n, { timeout: 60_000, polling: 'raf' });
  await page.screenshot({ path: join(dir, `${String(n).padStart(5, '0')}.png`) });
  if (n % 60 === 0) console.log(`${n}/${FRAMES} frames, ${((Date.now() - started) / 1000).toFixed(0)} s`);
}
await browser.close();
server.close();
execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-framerate', '30', '-i', join(dir, '%05d.png'),
  '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '20', '-movflags', '+faststart', out], { stdio: 'inherit' });
await rm(dir, { recursive: true });
console.log(`wrote ${out}`);
