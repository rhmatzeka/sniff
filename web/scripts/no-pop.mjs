// Gagal (exit 1) kalau ada elemen di dalam .adegan dengan opacity < 0.99 atau clip-path bukan none
// pada langkah gulir mana pun (tidak boleh ada animasi masuk / elemen muncul tiba-tiba).
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? '/home/mats/Projects/mentaribo/node_modules/playwright-core');
const base = process.env.BASE ?? 'http://127.0.0.1:8080';
const b = await chromium.launch({ executablePath: process.env.CHROME_PATH ?? `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
let bad = 0;
for (const [w, h] of [[1440, 900], [390, 844]]) {
  const page = await b.newPage({ viewport: { width: w, height: h } });
  await page.goto(base + '/', { waitUntil: 'networkidle' });
  const total = await page.evaluate(() => document.documentElement.scrollHeight);
  for (let y = 0; y < total; y += Math.round(h / 3)) {
    await page.evaluate((v) => scrollTo(0, v), y);
    await page.waitForTimeout(120);
    const found = await page.evaluate(() => {
      const out = [];
      for (const e of document.querySelectorAll('.adegan, .adegan *')) {
        const c = getComputedStyle(e);
        if (e.closest('svg') && e.tagName !== 'svg') continue;
        if (Number(c.opacity) < 0.99) out.push(`${e.tagName}.${e.className} opacity ${c.opacity}`);
        if (c.clipPath !== 'none' && !e.closest('.sembunyi') && !e.classList.contains('sembunyi')) out.push(`${e.tagName}.${e.className} clip-path ${c.clipPath}`);
      }
      return out.slice(0, 3);
    });
    if (found.length) { bad++; console.log(`GAGAL ${w}px y=${y}: ${found.join(' | ')}`); }
  }
  await page.close();
}
await b.close();
console.log(bad ? `no-pop: ${bad} langkah bermasalah` : 'no-pop: bersih');
process.exit(bad ? 1 : 0);
