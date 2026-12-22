// Plays the web build on an emulated phone by touch: the move stick, dragging to look, a tap to
// build, the on-screen buttons and the Research window. Saves a screenshot after each step.
// CDP's touchEnd lists the points that end. Usage: NODE_PATH=$(npm root -g) node crates/game3d/tools/touchtest.cjs <dist dir> <out dir>
const { chromium } = require('playwright');
const http = require('http'), fs = require('fs'), path = require('path');
const root = process.argv[2];
const out = process.argv[3] || '.';
fs.mkdirSync(out, { recursive: true });
const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };
const server = http.createServer((req, res) => {
  const p = path.join(root, new URL(req.url, 'http://x').pathname);
  fs.readFile(p, (e, b) => { if (e) { res.writeHead(404); res.end(); return; } res.writeHead(200, { 'content-type': types[path.extname(p)] || 'application/octet-stream' }); res.end(b); });
}).listen(0);

// The same layout as autonation_client::touch::TouchPad::layout, for an 844 x 390 phone.
const W = 844, H = 390;
const s = Math.min(Math.max(Math.min(W, H) * 0.13, 44), 76), gap = s * 0.25, r = s / 2;
const col = (i) => W - 12 - r - i * (s + gap);
const row = (i) => H - 70 - 12 - r - i * (s + gap);
const small = s * 0.8;
const topAt = (i) => [W - 12 - small / 2 - i * (small + gap), 70 + small / 2];
const THUMB = { Build: [0, 0], Dismantle: [1, 0], Jump: [0, 1], Rotate: [1, 1], Next: [0, 2], Prev: [1, 2] };
const TOP = { Research: 0, Close: 0, Map: 1, Walk: 1, Menu: 2, Hand: 3, Undo: 4, Upgrade: 5, Automate: 6, Rehire: 7, 'Clear jam': 8 };
const where = (name) => (name in THUMB ? [col(THUMB[name][0]), row(THUMB[name][1])] : topAt(TOP[name]));

(async () => {
  const port = server.address().port;
  const browser = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const ctx = await browser.newContext({ viewport: { width: W, height: H }, hasTouch: true, isMobile: true, deviceScaleFactor: 1 });
  const page = await ctx.newPage();
  const cdp = await ctx.newCDPSession(page);
  const errors = [];
  page.on('console', (m) => { if (m.type() === 'error' || m.text().includes('panic')) errors.push(m.text().slice(0, 300)); });
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto(`http://localhost:${port}/index.html?scenario=tutorial`);
  await page.waitForFunction(() => document.querySelector('#bevy').width > 300, null, { timeout: 120000 });
  // the loading screen is gone
  await page.waitForFunction(() => document.documentElement.dataset.ready === 'play', null, { timeout: 240000, polling: 500 });
  let n = 0;
  const shot = async (name) => { await page.screenshot({ timeout: 120000, path: path.join(out, `${String(n++).padStart(2, '0')}-${name}.png`) }); };
  const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points.map(([x, y], id) => ({ x, y, id })) });
  const wait = (ms) => page.waitForTimeout(ms);
  const tap = async (x, y) => { await touch('touchStart', [[x, y]]); await wait(120); await touch('touchEnd', [[x, y]]); await wait(400); };
  const press = (name) => tap(...where(name));
  const drag = async (from, to, steps, hold = 0) => {
    await touch('touchStart', [from]);
    for (let i = 1; i <= steps; i++) { await touch('touchMove', [[from[0] + (to[0] - from[0]) * i / steps, from[1] + (to[1] - from[1]) * i / steps]]); await wait(60); }
    await wait(hold);
    await touch('touchEnd', [to]);
    await wait(400);
  };

  // The first touch turns the touch controls on.
  await tap(420, 120);
  await wait(1500);
  await shot('touch-on');
  // Look down a little, pick the first building in the hotbar and tap to build it.
  await drag([560, 150], [560, 190], 6);
  await press('Next');
  await wait(1200);
  await shot('ghost');
  // a belt: one tap for its start, one for its end
  await tap(520, 150);
  await wait(2500);
  await tap(520, 150);
  await wait(2500);
  await shot('built');
  // Walk backwards with the stick, holding it.
  await drag([150, 250], [150, 320], 4, 1500);
  await wait(800);
  await shot('walked');
  // Hold the stick and see it drawn.
  await touch('touchStart', [[150, 250]]);
  await touch('touchMove', [[190, 200]]);
  await wait(600);
  await shot('stick');
  await touch('touchEnd', [[190, 200]]);
  await wait(400);
  // Research window, scroll it, close it.
  await press('Research');
  await wait(2000);
  await shot('research');
  await drag([420, 300], [420, 120], 6);
  await wait(800);
  await shot('research-scrolled');
  await press('Close');
  await wait(1200);
  // The build menu, by touch.
  await press('Menu');
  await wait(2000);
  await shot('build-menu');
  await press('Close');
  await wait(1200);
  // Map view and back.
  await press('Map');
  await wait(1500);
  await shot('map');
  await press('Walk');
  await wait(1200);
  await shot('back');
  await browser.close(); server.close();
  console.log(errors.length ? errors.join('\n') : 'no console errors');
})();
