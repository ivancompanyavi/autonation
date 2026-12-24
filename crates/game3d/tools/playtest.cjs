// Plays the web build like a person: starts the tutorial game, captures the mouse, opens the build
// menu, builds, opens the machine's panel, dismantles it, lays a belt, walks and opens the Research window. Saves a screenshot after each step.
// Usage: NODE_PATH=$(npm root -g) node crates/game3d/tools/playtest.cjs <dist dir> <out dir>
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
(async () => {
  const port = server.address().port;
  const browser = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  const errors = [];
  page.on('console', (m) => { if (m.type() === 'error' || m.text().includes('panic')) errors.push(m.text().slice(0, 300)); });
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto(`http://localhost:${port}/index.html?scenario=tutorial`);
  await page.waitForFunction(() => document.querySelector('#bevy').width > 300, null, { timeout: 120000 });
  // the loading screen is gone
  await page.waitForFunction(() => document.documentElement.dataset.ready === 'play', null, { timeout: 240000, polling: 500 });
  let n = 0;
  const shot = async (name) => { await page.screenshot({ timeout: 120000, path: path.join(out, `${String(n++).padStart(2, '0')}-${name}.png`) }); };
  // Software rendering runs at about a frame a second, so wait for frames, not time.
  const frames = (k) => page.evaluate((k) => new Promise((ok) => { const f = () => (k-- > 0 ? requestAnimationFrame(f) : ok()); f(); }), k);
  const locked = () => page.evaluate(() => !!document.pointerLockElement);
  const click = async () => { await page.mouse.down(); await frames(2); await page.mouse.up(); await frames(3); };
  const key = async (k, wait = 3) => { await page.keyboard.press(k); await frames(wait); };
  await shot('start');
  await page.mouse.move(640, 360);
  await click();
  console.log('pointer locked:', await locked());
  // Look down a little and open the build menu.
  await page.mouse.move(640, 420, { steps: 5 });
  await key('KeyQ');
  console.log('pointer locked with the build menu open:', await locked());
  // Point at the reception (first in the column of clients and design) and pick it with a click.
  await page.mouse.move(540, 160, { steps: 4 });
  await frames(3);
  await shot('build-menu');
  await click();
  console.log('pointer locked after picking:', await locked());
  await shot('hologram');
  await click();
  await shot('hologram-blocked');
  // Its panel, then dismantle mode.
  await key('KeyE');
  await shot('machine-panel');
  await key('KeyE');
  await key('KeyF');
  await shot('dismantle');
  await click();
  await shot('dismantled');
  await key('KeyF', 1);
  // A belt from here to a bit further on: one click for its start, one for its end.
  await key('Digit1');
  await click();
  await page.mouse.move(760, 200, { steps: 4 });
  await frames(3);
  await shot('belt-run');
  await click();
  await shot('belt-laid');
  // Walk back, then the Research window.
  await page.keyboard.down('KeyS'); await frames(3); await page.keyboard.up('KeyS');
  await key('Tab');
  await shot('research');
  console.log('pointer locked with the Research window open:', await locked());
  await browser.close(); server.close();
  console.log(errors.length ? errors.join('\n') : 'no console errors');
})();
