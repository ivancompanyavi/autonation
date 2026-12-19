const { chromium } = require('playwright');
const http = require('http'), fs = require('fs'), path = require('path');
// Plays the web build like a person: captures the mouse, walks, builds a data mine,
// opens the map. Usage: node tools/playtest.cjs <dist dir> <out dir>
const root = process.argv[2];
const out = process.argv[3] || '.';
const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };
const server = http.createServer((req, res) => {
  const p = path.join(root, new URL(req.url, 'http://x').pathname);
  fs.readFile(p, (e, b) => { if (e) { res.writeHead(404); res.end(); return; } res.writeHead(200, { 'content-type': types[path.extname(p)] || 'application/octet-stream' }); res.end(b); });
}).listen(8765);
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  page.on('console', (m) => { if (m.type() === 'error' || m.text().includes('panic')) console.log('console:', m.text().slice(0, 300)); });
  await page.goto('http://localhost:8765/index.html?scenario=sample&ticks=400');
  await page.waitForTimeout(25000);
  await page.screenshot({ path: path.join(out, 'play-0.png') });
  // Overhead (default): pick the data mine from the bar, place it where the cursor is.
  await page.mouse.move(640, 600, { steps: 4 });
  await page.keyboard.press('Digit2');
  await page.waitForTimeout(1500);
  await page.screenshot({ path: path.join(out, 'play-1.png') });
  await page.mouse.down(); await page.waitForTimeout(200); await page.mouse.up();
  await page.waitForTimeout(1500);
  // Lay a belt run by holding the button and sweeping.
  await page.keyboard.press('Digit1');
  await page.mouse.move(700, 560, { steps: 2 });
  await page.mouse.down();
  await page.mouse.move(900, 560, { steps: 12 });
  await page.mouse.up();
  await page.keyboard.press('Digit0');
  await page.waitForTimeout(2000);
  await page.screenshot({ path: path.join(out, 'play-2.png') });
  // Drop to the floor and walk.
  await page.keyboard.press('KeyV');
  await page.mouse.click(640, 360);
  await page.waitForTimeout(1000);
  console.log('pointer locked:', await page.evaluate(() => !!document.pointerLockElement));
  await page.keyboard.down('KeyS'); await page.waitForTimeout(1200); await page.keyboard.up('KeyS');
  await page.waitForTimeout(1500);
  await page.screenshot({ path: path.join(out, 'play-3.png') });
  await browser.close(); server.close();
})();
