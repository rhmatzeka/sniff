// Jarak antar panel: kertas di antara bingkai berurutan tidak boleh lebih dari 8% tinggi viewport (halaman komik, bukan lubang kertas).
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? '/home/mats/Projects/mentaribo/node_modules/playwright-core');
const base = process.env.BASE ?? 'http://127.0.0.1:8080';
const b = await chromium.launch({ executablePath: process.env.CHROME_PATH ?? `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
let bad = 0;
for (const [w, h] of [[1440, 900], [1280, 720], [1920, 1080], [390, 844], [360, 800]]) {
  const mob = w < 900;
  const page = await b.newPage({ viewport: { width: w, height: h }, hasTouch: mob, isMobile: mob });
  await page.goto(base + '/', { waitUntil: 'networkidle' });
  await page.evaluate(() => scrollTo(0, 0));
  const r = await page.evaluate(() => {
    const doc = (e) => { const r = e.getBoundingClientRect(); return [r.top + scrollY, r.bottom + scrollY]; };
    const out = [];
    const sc = [...document.querySelectorAll('.adegan')];
    // kotak utama tiap bab: adegan 1 = panggung lengket, 2 = panel pucat, 3/4 = jendela bingkai, 5 = panel penuh
    const boxes = [doc(sc[0].querySelector('.s1stick')), doc(sc[1].querySelector('.pale')), doc(sc[2].querySelector('.panel-k.fr .isi')), doc(sc[3].querySelector('.panel-k.fr .isi')), doc(sc[4].querySelector('.panel-k.besar'))];
    // adegan 1: saat tuntas disematkan, panggungnya berakhir di akhir pin
    const pin = sc[0].querySelector('.s1pin'); boxes[0] = [boxes[0][0], doc(pin)[1]];
    for (let i = 1; i < boxes.length; i++) out.push(boxes[i][0] - boxes[i - 1][1]);
    return { out, vh: innerHeight };
  });
  const lim = h * 0.08;
  const ok = r.out.every((g) => g <= lim);
  console.log(`${ok ? 'ok   ' : 'GAGAL'} ${w}x${h}: jarak antar panel (px) ${r.out.map((g) => Math.round(g)).join(', ')} (maks ${Math.round(lim)})`);
  if (!ok) bad++;
  await page.close();
}
await b.close();
process.exit(bad ? 1 : 0);
