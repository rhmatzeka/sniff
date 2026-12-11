// Sendi detektif pembuka: potongan tubuh (kepala, badan, lengan, ekor, kaki, bayangan) harus bergerak sebagai satu tubuh.
// Titik penanda ditaruh di koordinat panel yang sama pada tiap potongan; selama langkah belum aktif semuanya harus jatuh
// di satu titik layar (selisih <= 2 px), di posisi gulir mana pun.
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? '/home/mats/Projects/mentaribo/node_modules/playwright-core');
const base = process.env.BASE ?? 'http://127.0.0.1:8080';
const b = await chromium.launch({ executablePath: process.env.CHROME_PATH ?? `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
let bad = 0;
for (const [w, h] of [[1920, 1080], [1440, 900], [390, 844]]) {
  const mob = w < 900;
  const page = await b.newPage({ viewport: { width: w, height: h }, hasTouch: mob, isMobile: mob });
  await page.goto(base + '/', { waitUntil: 'networkidle' });
  for (const us of [0, 0.1, 0.17]) {
    await page.evaluate((us) => {
      const a = document.querySelector('.adegan.a1');
      const pin = a.querySelector('.s1pin');
      const top = a.getBoundingClientRect().top + scrollY;
      scrollTo(0, top + us * Math.max(1, pin.offsetHeight - innerHeight));
    }, us);
    await page.waitForTimeout(1500); // biar lerp gulir tuntas
    const r = await page.evaluate(() => {
      const out = {};
      for (const l of document.querySelectorAll('.adegan.a1 .ly[data-k="fig"]')) {
        const c = (l.dataset.cr ?? '0,0,1,1').split(',').map(Number);
        let p = l.querySelector(':scope > .sendi');
        if (!p) { p = document.createElement('i'); p.className = 'sendi'; l.append(p); }
        p.style.cssText = `position:absolute;width:0;height:0;left:${((0.5 - c[0]) / c[2]) * 100}%;top:${((0.45 - c[1]) / c[3]) * 100}%`;
        const q = p.getBoundingClientRect();
        out[l.dataset.w] = [q.left, q.top];
      }
      return out;
    });
    const ys = Object.values(r).map((v) => v[1]), xs = Object.values(r).map((v) => v[0]);
    const spread = Math.max(Math.max(...ys) - Math.min(...ys), Math.max(...xs) - Math.min(...xs));
    const ok = spread <= 2;
    console.log(`${ok ? 'ok   ' : 'GAGAL'} ${w}x${h} gulir ${us}: selisih ${spread.toFixed(1)} px  ${Object.entries(r).map(([k, v]) => `${k}:${Math.round(v[1])}`).join(' ')}`);
    if (!ok) bad++;
  }
  await page.close();
}
await b.close();
process.exit(bad ? 1 : 0);
