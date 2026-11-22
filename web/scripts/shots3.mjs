// Tangkapan v3: tiap bab di 0/25/50/75/100% + pointer kiri/kanan, urutan frame + contact sheet, dan fps.
import { createRequire } from 'node:module';
import sharp from 'sharp';
const require = createRequire(import.meta.url);
const { chromium } = require('/home/mats/Projects/mentaribo/node_modules/playwright-core');
const out = process.env.SHOTS_DIR ?? '/home/mats/Projects/cek-agent/shots-komik';
const b = await chromium.launch({ executablePath: `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
const jeda = (p, ms) => p.waitForTimeout(ms);
for (const [tag, w, h] of [['d', 1440, 900], ['m', 390, 844]]) {
  const page = await b.newPage({ viewport: { width: w, height: h }, hasTouch: tag === 'm', isMobile: tag === 'm' });
  await page.goto('http://127.0.0.1:8080/', { waitUntil: 'networkidle' });
  const sc = await page.$$eval('.adegan', (els) => els.map((e) => [e.offsetTop, e.offsetHeight]));
  for (let i = 0; i < sc.length; i++) {
    const [top, ht] = sc[i];
    const span = w >= 900 ? ht - h : ht + h * 0.2;
    const base = w >= 900 ? top : top - h * 0.7;
    for (const f of [0, 0.5, 1]) {
      await page.evaluate((y) => scrollTo(0, y), base + span * f);
      await jeda(page, 1500);
      await page.screenshot({ path: `${out}/v3-${tag}-0${i + 1}-${Math.round(f * 100)}.png` });
    }
  }
  // urutan frame pada bab 1 (12 frame) -> contact sheet
  const [top, ht] = sc[0];
  const span = w >= 900 ? ht - h : ht + h * 0.2;
  const base = w >= 900 ? top : top - h * 0.7;
  const frames = [];
  for (let k = 0; k < 12; k++) {
    await page.evaluate((y) => scrollTo(0, y), base + (span * k) / 11);
    await jeda(page, 450);
    frames.push(await page.screenshot());
  }
  const fw = Math.round(w / 3), fh = Math.round(h / 3);
  const tiles = await Promise.all(frames.map((f) => sharp(f).resize(fw, fh).toBuffer()));
  await sharp({ create: { width: fw * 4, height: fh * 3, channels: 3, background: '#888' } }).composite(tiles.map((t, i) => ({ input: t, left: (i % 4) * fw, top: Math.floor(i / 4) * fh }))).png().toFile(`${out}/v3-${tag}-contact.png`);
  await page.close();
}
await b.close();
