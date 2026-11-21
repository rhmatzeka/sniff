// Pembuka: (1) setelah kertas tepi masuk, bingkai panel tetap di tempat walau kamera mendorong masuk (tidak membesar
// kembali jadi layar penuh); (2) detektif berjalan dengan kaki menapak: di setiap saat sol terendah tetap di garis tanah
// (selisih <= 3 px) dan kedua kaki bergantian terangkat.
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? '/home/mats/Projects/mentaribo/node_modules/playwright-core');
const base = process.env.BASE ?? 'http://127.0.0.1:8080';
const b = await chromium.launch({ executablePath: process.env.CHROME_PATH ?? `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
let bad = 0;
const lapor = (ok, msg) => { console.log(`${ok ? 'ok   ' : 'GAGAL'} ${msg}`); if (!ok) bad++; };
for (const [w, h] of [[1800, 930], [1440, 900], [390, 844]]) {
  const mob = w < 900;
  const page = await b.newPage({ viewport: { width: w, height: h }, hasTouch: mob, isMobile: mob });
  await page.goto(base + '/', { waitUntil: 'networkidle' });
  const ke = (us) => page.evaluate((us) => { const a = document.querySelector('.adegan.a1'); const pin = a.querySelector('.s1pin'); scrollTo(0, a.getBoundingClientRect().top + scrollY + us * Math.max(1, pin.offsetHeight - innerHeight)); }, us);
  const tepi = () => page.evaluate(() => Object.fromEntries(['mg-t', 'mg-l', 'mg-r', 'mg-b'].map((k) => { const r = document.querySelector('.adegan.a1 .' + k).getBoundingClientRect(); return [k, [r.left, r.top, r.right, r.bottom].map(Math.round)]; })));
  await ke(0.5); await page.waitForTimeout(1400); const t1 = await tepi();
  await ke(1); await page.waitForTimeout(1400); const t2 = await tepi();
  const geser = Math.max(...Object.keys(t1).flatMap((k) => t1[k].map((v, i) => Math.abs(v - t2[k][i]))));
  lapor(geser <= 2, `${w}x${h}: bingkai kertas gulir 0.5 -> 1 bergeser ${geser} px`);
  // jalan di tempat: biarkan siklus berjalan (diam = langkah pelan), ambil 16 sampel
  await ke(0.7); await page.waitForTimeout(1200);
  const s = [];
  for (let i = 0; i < 16; i++) {
    s.push(await page.evaluate(() => [...document.querySelectorAll('.kaki-rig .sepatu')].map((e) => e.getBoundingClientRect().bottom)));
    await page.waitForTimeout(160);
  }
  const terendah = s.map((v) => Math.max(...v));
  const sebar = Math.max(...terendah) - Math.min(...terendah);
  const angkat = Math.max(...s.map((v) => Math.abs(v[0] - v[1])));
  lapor(sebar <= 3, `${w}x${h}: sol terendah naik-turun ${sebar.toFixed(1)} px (harus menapak)`);
  lapor(angkat >= 8, `${w}x${h}: beda tinggi dua sepatu maks ${angkat.toFixed(1)} px (harus bergantian terangkat)`);
  await page.close();
}
await b.close();
process.exit(bad ? 1 : 0);
