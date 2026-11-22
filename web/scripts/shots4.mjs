// Tangkapan v4: tiap adegan dan transisi di beberapa posisi gulir (desktop + HP) + contact sheet 24 frame seluruh halaman.
import { createRequire } from 'node:module';
import sharp from 'sharp';
const require = createRequire(import.meta.url);
const { chromium } = require('/home/mats/Projects/mentaribo/node_modules/playwright-core');
const out = process.env.SHOTS_DIR ?? '/home/mats/Projects/cek-agent/shots-komik';
const b = await chromium.launch({ executablePath: `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
for (const [tag, w, h] of [['d', 1440, 900], ['m', 390, 844]]) {
  const page = await b.newPage({ viewport: { width: w, height: h }, hasTouch: tag === 'm', isMobile: tag === 'm' });
  await page.goto('http://127.0.0.1:8080/', { waitUntil: 'networkidle' });
  const secs = await page.$$eval('.adegan, .zoom', (els) => els.map((e) => [e.className.split(' ').slice(0, 2).join('-'), e.offsetTop, e.offsetHeight]));
  for (const [name, top, ht] of secs) {
    const zoom = name.startsWith('zoom');
    const fr = zoom ? [0, 0.35, 0.65, 0.85, 1] : [-0.5, 0.25, 0.7];
    for (const f of fr) {
      const y = zoom ? top + (ht - h) * f : top + (ht + h) * (f + 0.5) / 1 - h;
      await page.evaluate((v) => scrollTo(0, v), Math.max(0, y));
      await page.waitForTimeout(1300);
      await page.screenshot({ path: `${out}/v4-${tag}-${name}-${Math.round(f * 100)}.png` });
    }
  }
  const total = await page.evaluate(() => document.documentElement.scrollHeight - innerHeight);
  const frames = [];
  for (let k = 0; k < 24; k++) {
    await page.evaluate((y) => scrollTo(0, y), (total * k) / 23);
    await page.waitForTimeout(500);
    frames.push(await page.screenshot());
  }
  const fw = Math.round(w / (tag === 'd' ? 3.5 : 2)), fh = Math.round(h / (tag === 'd' ? 3.5 : 2));
  const cols = tag === 'd' ? 4 : 8, rows = 24 / cols;
  const tiles = await Promise.all(frames.map((f) => sharp(f).resize(fw, fh).toBuffer()));
  await sharp({ create: { width: fw * cols, height: fh * rows, channels: 3, background: '#888' } }).composite(tiles.map((t, i) => ({ input: t, left: (i % cols) * fw, top: Math.floor(i / cols) * fh }))).png().toFile(`${out}/v4-${tag}-contact.png`);
  await page.close();
}
await b.close();
