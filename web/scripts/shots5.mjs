// Tangkapan v5: intro->bab 1 (6 langkah), tiap zoom (6 langkah), tinta (4 langkah), desktop + HP, + contact sheet.
import { createRequire } from 'node:module';
import sharp from 'sharp';
const require = createRequire(import.meta.url);
const { chromium } = require('/home/mats/Projects/mentaribo/node_modules/playwright-core');
const out = process.env.SHOTS_DIR ?? '/home/mats/Projects/cek-agent/shots-komik';
const b = await chromium.launch({ executablePath: `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
async function seq(page, name, ys, tag) {
  const files = [];
  for (let i = 0; i < ys.length; i++) {
    await page.evaluate((y) => scrollTo(0, y), Math.max(0, ys[i]));
    await page.waitForTimeout(1400);
    files.push(await page.screenshot());
    await sharp(files[i]).toFile(`${out}/v5-${tag}-${name}-${i + 1}.png`);
  }
  return files;
}
async function sheet(files, file, cols, w, h) {
  const fw = Math.round(w / cols * 1.0) , fh = Math.round(h / cols * 1.0);
  const rows = Math.ceil(files.length / cols);
  const tiles = await Promise.all(files.map((f) => sharp(f).resize(fw, fh).toBuffer()));
  await sharp({ create: { width: fw * cols, height: fh * rows, channels: 3, background: '#888' } }).composite(tiles.map((t, i) => ({ input: t, left: (i % cols) * fw, top: Math.floor(i / cols) * fh }))).png().toFile(file);
}
for (const [tag, w, h] of [['d', 1440, 900], ['m', 390, 844]]) {
  const page = await b.newPage({ viewport: { width: w, height: h }, hasTouch: tag === 'm', isMobile: tag === 'm' });
  await page.goto('http://127.0.0.1:8080/', { waitUntil: 'networkidle' });
  const all = [];
  all.push(...await seq(page, 'intro', [0, 1, 2, 3, 4, 5, 6, 7].map((f) => f * h * 0.25 * 1.1), tag));
  const pins = await page.$$eval('.zs', (els) => els.map((e) => { const p = e.querySelector('.zpin'); const k = e.querySelector('.kolase'); return [e.offsetTop, p.offsetHeight, k.offsetHeight]; }));
  if (tag === 'd') {
    for (let i = 0; i < pins.length; i++) {
      const [top, H, kh] = pins[i];
      const start = top + kh * 0.55, end = top + H - h;
      all.push(...await seq(page, `zoom${i + 1}`, [0, 0.25, 0.5, 0.7, 0.85, 1].map((f) => start + (end - start) * f), tag));
    }
    const [t4, H4] = pins[2];
    all.push(...await seq(page, 'tinta', [0.55, 0.7, 0.85, 1, 1.15, 1.3].map((f, i) => t4 + H4 - h + (f - 1) * h * 0.9), tag));
    const [t5] = pins[3];
    all.push(...await seq(page, 'balik', [-0.9, -0.6, -0.3, 0, 0.3, 0.6].map((f) => t5 + f * h), tag));
  } else {
    const t = await page.$eval('.a5', (e) => e.offsetTop);
    all.push(...await seq(page, 'tinta', [-1.1, -0.8, -0.5, -0.2].map((f) => t + f * h * 0.5), tag));
  }
  await sheet(all, `${out}/v5-${tag}-contact.png`, 8, w, h);
  await page.close();
}
await b.close();
