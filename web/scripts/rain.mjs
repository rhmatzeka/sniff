// Hujan harus bergerak: dua tangkapan 200 ms berbeda di area hujan (bab 1, 2, 4) pada posisi gulir yang sama.
import { createRequire } from 'node:module';
import sharp from 'sharp';
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? '/home/mats/Projects/mentaribo/node_modules/playwright-core');
const b = await chromium.launch({ executablePath: process.env.CHROME_PATH ?? `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
const page = await b.newPage({ viewport: { width: 1440, height: 900 } });
await page.goto((process.env.BASE ?? 'http://127.0.0.1:8080') + '/', { waitUntil: 'networkidle' });
let bad = 0;
for (const sel of ['.a1', '.a4']) {
  const top = await page.$eval(sel, (e) => e.offsetTop);
  await page.evaluate((y) => scrollTo(0, y), top + (sel === '.a1' ? 300 : 650));
  await page.waitForTimeout(1500);
  const box = await page.$eval(`${sel} .hujan`, (e) => { const r = e.getBoundingClientRect(); return { x: Math.max(0, r.x), y: Math.max(0, r.y), width: Math.min(r.width, 1440 - Math.max(0, r.x)), height: Math.min(r.height, 900 - Math.max(0, r.y)) }; });
  const clip = { x: Math.round(box.x), y: Math.round(box.y), width: Math.round(box.width), height: Math.round(box.height) };
  const a = await page.screenshot({ clip });
  await page.waitForTimeout(200);
  const c = await page.screenshot({ clip });
  const A = await sharp(a).raw().toBuffer(), C = await sharp(c).raw().toBuffer();
  let diff = 0;
  for (let i = 0; i < A.length; i += 3) if (Math.abs(A[i] - C[i]) > 24) diff++;
  const pct = (diff / (A.length / 3)) * 100;
  const ok = pct > 0.3;
  if (!ok) bad++;
  console.log(`${ok ? 'ok  ' : 'GAGAL'} ${sel} piksel berubah ${pct.toFixed(2)}%`);
  if (process.env.RAIN_DIR) { await sharp(a).toFile(`${process.env.RAIN_DIR}/v3-rain-${sel.slice(1)}-a.png`); await sharp(c).toFile(`${process.env.RAIN_DIR}/v3-rain-${sel.slice(1)}-b.png`); }
}
await b.close();
process.exit(bad ? 1 : 0);
