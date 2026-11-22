// v7: satu sapuan gulir seluruh halaman per 0,25 viewport (desktop + HP) -> contact sheet dan deteksi frame hitam berurutan.
import { createRequire } from 'node:module';
import sharp from 'sharp';
const require = createRequire(import.meta.url);
const { chromium } = require('/home/mats/Projects/mentaribo/node_modules/playwright-core');
const out = process.env.SHOTS_DIR ?? '/home/mats/Projects/cek-agent/shots-komik';
const b = await chromium.launch({ executablePath: `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
for (const [tag, w, h] of [['d', 1440, 900], ['m', 390, 844]].filter(([t]) => !process.env.ONLY || t === process.env.ONLY)) {
  const page = await b.newPage({ viewport: { width: w, height: h }, hasTouch: tag === 'm', isMobile: tag === 'm' });
  await page.goto('http://127.0.0.1:8080/', { waitUntil: 'networkidle' });
  const total = await page.evaluate(() => document.documentElement.scrollHeight - innerHeight);
  const batas = await page.$eval('.penutup', (e) => e.offsetTop);
  let gap = 0;
  const step = h * 0.25;
  const frames = [];
  let run = 0, maxRun = 0;
  for (let y = 0, i = 0; y <= total; y += step, i++) {
    await page.evaluate((v) => scrollTo(0, v), y);
    await page.waitForTimeout(tag === 'd' ? 900 : 600);
    const buf = await page.screenshot();
    frames.push(buf);
    const st = await sharp(buf).resize(48, 30).stats();
    const mean = (st.channels[0].mean + st.channels[1].mean + st.channels[2].mean) / 3;
    const sd = (st.channels[0].stdev + st.channels[1].stdev + st.channels[2].stdev) / 3;
    const dark = mean < 40 && sd < 25;
    const raw = await sharp(buf).resize(96, 60).raw().toBuffer();
    let paper = 0;
    for (let q = 0; q < raw.length; q += 3) if (Math.abs(raw[q] - 239) < 7 && Math.abs(raw[q + 1] - 237) < 7 && Math.abs(raw[q + 2] - 232) < 7) paper++;
    const pf = paper / (raw.length / 3);
    if (y > h * 1.2 && y < batas - h * 0.2 && pf > 0.85) { gap++; console.log('GAP kertas', tag, 'y=' + y, (pf * 100).toFixed(0) + '%'); }
    run = dark ? run + 1 : 0; maxRun = Math.max(maxRun, run);
    if (i % 4 === 0) await sharp(buf).toFile(`${out}/${process.env.VTAG ?? 'v7'}-${tag}-${String(i).padStart(3, '0')}.png`);
  }
  console.log(tag, 'frame kertas kosong >85%:', gap);
  if (gap) process.exitCode = 1;
  console.log(tag, 'frames', frames.length, 'maks frame hitam berurutan', maxRun);
  const cols = 8, fw = Math.round(w / (tag === 'd' ? 5 : 2.6)), fh = Math.round(h / (tag === 'd' ? 5 : 2.6));
  const rows = Math.ceil(frames.length / cols);
  const tiles = await Promise.all(frames.map((f) => sharp(f).resize(fw, fh).toBuffer()));
  await sharp({ create: { width: fw * cols, height: fh * rows, channels: 3, background: '#888' } }).composite(tiles.map((t, i) => ({ input: t, left: (i % cols) * fw, top: Math.floor(i / cols) * fh }))).png().toFile(`${out}/${process.env.VTAG ?? 'v7'}-${tag}-contact.png`);
  await page.close();
}
await b.close();
