// Tangkapan v2: tiap bab di 0/25/50/75/100% + pointer kiri/kanan, urutan frame + contact sheet, dan fps.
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
    for (const f of [0, 0.25, 0.5, 0.75, 1]) {
      await page.evaluate((y) => scrollTo(0, y), base + span * f);
      await jeda(page, 1500);
      await page.screenshot({ path: `${out}/v2-${tag}-0${i + 1}-${Math.round(f * 100)}.png` });
    }
    if (w >= 900) {
      await page.evaluate((y) => scrollTo(0, y), base + span * 0.5);
      for (const [n, x] of [['kiri', 5], ['kanan', w - 5]]) { await page.mouse.move(x, h / 2, { steps: 5 }); await jeda(page, 1200); await page.screenshot({ path: `${out}/v2-${tag}-0${i + 1}-ptr-${n}.png` }); }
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
  await sharp({ create: { width: fw * 4, height: fh * 3, channels: 3, background: '#888' } }).composite(tiles.map((t, i) => ({ input: t, left: (i % 4) * fw, top: Math.floor(i / 4) * fh }))).png().toFile(`${out}/v2-${tag}-contact.png`);
  // fps: CPU 4x, scroll + pointer
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: 4 });
  await page.evaluate((y) => scrollTo(0, y), base + span * 0.2);
  await jeda(page, 800);
  const fps = await page.evaluate(
    (y0) => new Promise((res) => {
      let n = 0, t0 = performance.now(), y = y0;
      const step = (now) => {
        n++;
        y += 6;
        scrollTo(0, y);
        if (now - t0 < 3000) requestAnimationFrame(step);
        else res((n * 1000) / (now - t0));
      };
      requestAnimationFrame(step);
    }),
    base + span * 0.2,
  );
  console.log(tag, 'fps (4x CPU, scroll):', fps.toFixed(1));
  await page.close();
}
await b.close();
