// Plays the web build like a person: starts the tutorial game, captures the mouse, builds,
// walks, opens the Research window and skips the tutorial. Saves a screenshot after each step.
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
  await page.goto(`http://localhost:${port}/index.html`);
  await page.waitForFunction(() => document.querySelector('#bevy').width > 300, null, { timeout: 120000 });
  await page.waitForTimeout(8000);
  let n = 0;
  const shot = async (name) => { await page.screenshot({ path: path.join(out, `${String(n++).padStart(2, '0')}-${name}.png`) }); };
  await shot('start');
  await page.mouse.click(640, 360);
  await page.waitForTimeout(1000);
  console.log('pointer locked:', await page.evaluate(() => !!document.pointerLockElement));
  // Look down a little, pick the university (slot 2 in the first tutorial step) and build it.
  await page.mouse.move(640, 420, { steps: 5 });
  await page.keyboard.press('Digit2');
  await page.waitForTimeout(1500);
  await shot('ghost');
  await page.mouse.down(); await page.waitForTimeout(150); await page.mouse.up();
  await page.waitForTimeout(2500);
  await shot('built');
  // Walk back and look at it.
  await page.keyboard.down('KeyS'); await page.waitForTimeout(800); await page.keyboard.up('KeyS');
  await page.keyboard.press('KeyQ');
  await page.waitForTimeout(1500);
  await shot('walked');
  // Research window, then skip the tutorial from it.
  await page.keyboard.press('Tab');
  await page.waitForTimeout(2000);
  await shot('research');
  console.log('pointer locked with the window open:', await page.evaluate(() => !!document.pointerLockElement));
  await browser.close(); server.close();
  console.log(errors.length ? errors.join('\n') : 'no console errors');
})();
