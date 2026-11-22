// Cek scroll horizontal: gagal (exit 1) kalau scrollWidth > clientWidth di salah satu lebar/halaman.
// Pakai: BASE=http://127.0.0.1:8080 REPORT_ID=<id> node scripts/overflow.mjs
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? '/home/mats/Projects/mentaribo/node_modules/playwright-core');
const base = process.env.BASE ?? 'http://127.0.0.1:8080';
const chrome = process.env.CHROME_PATH ?? `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome`;
const paths = ['/', '/daftar', `/r/${process.env.REPORT_ID ?? '44692758-a84c-4932-9954-c3ef75144212'}`];
const widths = [320, 390, 768, 1280, 1920];
const b = await chromium.launch({ executablePath: chrome });
let bad = 0;
for (const w of widths) {
  const page = await b.newPage({ viewport: { width: w, height: 900 } });
  for (const p of paths) {
    await page.goto(base + p, { waitUntil: 'networkidle' });
    const r = await page.evaluate(() => {
      const de = document.documentElement;
      let el = '';
      const lim = de.clientWidth;
      for (const e of document.body.querySelectorAll('*')) {
        const b = e.getBoundingClientRect();
        if (b.right > lim + 1 && !e.closest('svg') && getComputedStyle(e).position !== 'fixed') { el = e.tagName + '.' + e.className; break; }
      }
      return { sw: Math.max(de.scrollWidth, document.body.scrollWidth), cw: de.clientWidth, el };
    });
    const ok = r.sw <= r.cw;
    if (!ok) bad++;
    console.log(`${ok ? 'ok  ' : 'GAGAL'} ${String(w).padStart(4)} ${p.slice(0, 12).padEnd(12)} scroll ${r.sw} / ${r.cw}${ok ? '' : ' pelanggar: ' + r.el}`);
  }
  await page.close();
}
await b.close();
process.exit(bad ? 1 : 0);
