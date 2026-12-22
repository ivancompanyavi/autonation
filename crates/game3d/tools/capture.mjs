// Takes the progress screenshots: opens the web build at fixed viewpoints and saves PNGs,
// plus a small gallery page. Usage: node crates/game3d/tools/capture.mjs <dist dir> <out dir> [view ...]
// SETTLE=<frames> changes how many frames each view draws before its picture is taken.
import { createRequire } from 'node:module';
const { chromium } = createRequire(import.meta.url)('playwright');
import { createServer } from 'node:http';
import { readFile, mkdir, writeFile } from 'node:fs/promises';
import { extname, join, resolve } from 'node:path';

const [dist = 'dist', out = 'captures', ...only] = process.argv.slice(2);
const settle = process.env.SETTLE ? `&settle=${process.env.SETTLE}` : '';
// Few and small: this checks that the web demo still draws, and a runner without a graphics card needs
// minutes per picture. The pictures that set the bar come from the native build (tools/shots.sh).
const ALL = [
  { name: 'garage', query: 'capture=garage', title: 'The Garage from its south-east corner' },
  { name: 'line', query: 'capture=line', title: 'On foot: the Series A line from its south end' },
  { name: 'campus-yard', query: 'capture=campus-yard', title: 'The yard and the town around it' },
  { name: 'map', query: 'capture=map', title: 'The whole factory from above' },
  // not a viewpoint: the game as a visitor opens it, through the loading screen to its title. No picture: the
  // game keeps drawing, and on a slow runner without a graphics card a picture then never gets its turn.
  { name: 'play', query: '', live: true },
];
const unknown = only.filter((n) => !ALL.some((v) => v.name === n));
if (unknown.length) throw new Error(`no such view: ${unknown.join(', ')}`);
const VIEWS = only.length ? ALL.filter((v) => only.includes(v.name)) : ALL;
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
const port = server.address().port;

await mkdir(out, { recursive: true });
const browser = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
const results = [];
for (const v of VIEWS) {
  const page = await browser.newPage({ viewport: { width: 640, height: 360 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  const started = Date.now();
  await page.goto(`http://localhost:${port}/index.html?${v.query}${settle}`);
  try {
    await page.waitForFunction((n) => document.title === `ready:${n}` || document.documentElement.dataset.ready === n, v.name, { timeout: 240_000, polling: 500 });
  } catch (e) {
    console.error(`${v.name}: never became ready`, errors.slice(0, 5));
    await page.screenshot({ timeout: 120_000, path: join(out, `${v.name}-failed.png`) });
    process.exitCode = 1;
    await page.close();
    continue;
  }
  await page.waitForTimeout(500);
  if (v.live) {
    const panic = errors.find((e) => e.includes('panicked'));
    if (panic) process.exitCode = 1;
    console.log(`${v.name}: ${panic ?? 'ok'} in ${((Date.now() - started) / 1000).toFixed(1)} s`);
    await page.close();
    continue;
  }
  await page.screenshot({ timeout: 120_000, path: join(out, `${v.name}.png`) });
  const secs = ((Date.now() - started) / 1000).toFixed(1);
  console.log(`${v.name}: ok in ${secs} s`);
  results.push({ ...v, secs });
  await page.close();
}
await browser.close();
server.close();

const stamp = new Date().toISOString().replace('T', ' ').slice(0, 16) + ' UTC';
const sha = (process.env.GITHUB_SHA ?? '').slice(0, 7);
await writeFile(
  join(out, 'index.html'),
  `<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Autonation 3D: latest screenshots</title>
<style>body{font-family:system-ui,sans-serif;background:#f4efe3;color:#24222a;margin:16px;max-width:1300px}
img{width:100%;border:2px solid #24222a;border-radius:6px}figure{margin:0 0 24px}figcaption{margin:6px 0;font-size:18px}</style>
<h1>Autonation 3D: latest screenshots</h1>
<p>${stamp}${sha ? ` · commit ${sha}` : ''} · <a href="../">play it (desktop)</a></p>
${results.map((r) => `<figure><figcaption>${r.title}</figcaption><a href="${r.name}.png"><img src="${r.name}.png" alt="${r.title}"></a></figure>`).join('\n')}
`,
);
