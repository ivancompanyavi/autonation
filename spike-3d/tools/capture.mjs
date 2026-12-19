// Takes the progress screenshots: opens the web build at fixed viewpoints and saves PNGs,
// plus a small gallery page. Usage: node tools/capture.mjs <dist dir> <out dir>
import { createRequire } from 'node:module';
const { chromium } = createRequire(import.meta.url)('playwright');
import { createServer } from 'node:http';
import { readFile, mkdir, writeFile } from 'node:fs/promises';
import { extname, join, resolve } from 'node:path';

const [dist = 'dist', out = 'captures'] = process.argv.slice(2);
const VIEWS = [
  { name: 'overhead', query: 'capture=overhead', title: 'The sample line from above (the default view)' },
  { name: 'overhead-close', query: 'capture=overhead-close', title: 'Coder and reviewer agents, close up from above' },
  { name: 'map', query: 'capture=map', title: 'The whole factory' },
  { name: 'stress-map', query: 'capture=map&scenario=stress', title: 'Stress test: 304 buildings' },
  { name: 'entrance', query: 'capture=entrance', title: 'On foot: walking up to the sample line' },
  { name: 'coder', query: 'capture=coder', title: 'On foot: a coder agent at work' },
];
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
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  const started = Date.now();
  await page.goto(`http://localhost:${port}/index.html?${v.query}`);
  try {
    await page.waitForFunction((n) => document.title === `ready:${n}`, v.name.replace('stress-', ''), { timeout: 240_000, polling: 500 });
  } catch (e) {
    console.error(`${v.name}: never became ready`, errors.slice(0, 5));
    await page.screenshot({ path: join(out, `${v.name}-failed.png`) });
    process.exitCode = 1;
    await page.close();
    continue;
  }
  await page.waitForTimeout(500);
  await page.screenshot({ path: join(out, `${v.name}.png`) });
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
