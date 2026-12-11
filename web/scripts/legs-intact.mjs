// Detektif pembuka harus utuh di dalam bingkai: setelah ia naik dari kabut (gulir >= 0.5), sepatu tidak boleh terpotong
// kertas bawah (.mg-b) atau tepi layar, dan topi tidak boleh terpotong tepi atas. Diuji di beberapa ukuran layar.
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? '/home/mats/Projects/mentaribo/node_modules/playwright-core');
const base = process.env.BASE ?? 'http://127.0.0.1:8080';
const b = await chromium.launch({ executablePath: process.env.CHROME_PATH ?? `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
let bad = 0;
for (const [w, h] of [[1920, 1080], [1800, 930], [1440, 900], [1280, 720], [390, 844], [360, 800]]) {
  const mob = w < 900;
  const page = await b.newPage({ viewport: { width: w, height: h }, hasTouch: mob, isMobile: mob });
  await page.goto(base + '/', { waitUntil: 'networkidle' });
  for (const us of [0.5, 0.7, 0.85, 1]) {
    await page.evaluate((us) => {
      const a = document.querySelector('.adegan.a1');
      const pin = a.querySelector('.s1pin');
      scrollTo(0, a.getBoundingClientRect().top + scrollY + us * Math.max(1, pin.offsetHeight - innerHeight));
    }, us);
    await page.waitForTimeout(1400);
    const r = await page.evaluate(() => {
      const a = document.querySelector('.adegan.a1');
      const box = (sel) => a.querySelector(sel)?.getBoundingClientRect();
      const st = box('.s1stick'), mb = box('.mg-b'), mt = box('.mg-t');
      const bawah = Math.min(st.bottom, innerHeight, mb && mb.height > 0 ? mb.top : Infinity);
      const atas = Math.max(st.top, 0, mt ? mt.bottom : 0);
      const kaki = Math.max(...[...a.querySelectorAll('.kaki-rig .sepatu')].map((e) => e.getBoundingClientRect().bottom));
      const topi = a.querySelector('.ly[data-w="head"] img').getBoundingClientRect().top;
      return { bawah, atas, kaki, topi };
    });
    const ok = r.kaki <= r.bawah - 4 && r.topi >= r.atas;
    console.log(`${ok ? 'ok   ' : 'GAGAL'} ${w}x${h} gulir ${us}: sepatu ${Math.round(r.kaki)} / batas bawah ${Math.round(r.bawah)}, topi ${Math.round(r.topi)} / batas atas ${Math.round(r.atas)}`);
    if (!ok) bad++;
  }
  await page.close();
}
await b.close();
process.exit(bad ? 1 : 0);
