// Tangkapan layar beranda per adegan (0/33/66/100% dari tiap bab menempel) ke SHOTS_DIR.
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { chromium } = require('/home/mats/Projects/mentaribo/node_modules/playwright-core');
const out = process.env.SHOTS_DIR ?? '/home/mats/Projects/cek-agent/shots-komik';
const b = await chromium.launch({ executablePath: `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
for (const [tag, w, h] of [['d', 1440, 900], ['m', 390, 844]]) {
  const page = await b.newPage({ viewport: { width: w, height: h } });
  await page.goto('http://127.0.0.1:8080/', { waitUntil: 'networkidle' });
  await page.screenshot({ path: `${out}/${tag}-00-atas.png` });
  const sc = await page.$$eval('.adegan', (els) => els.map((e) => [e.offsetTop, e.offsetHeight]));
  for (let i = 0; i < sc.length; i++) {
    const [top, ht] = sc[i];
    const span = w >= 900 ? ht - h : ht;
    for (const f of w >= 900 ? [0, 0.33, 0.66, 1] : [0, 0.5, 1]) {
      await page.evaluate((y) => scrollTo(0, y), top + span * f - (w >= 900 ? 0 : 0) + (f === 1 && w >= 900 ? -2 : 0));
      await page.waitForTimeout(1300);
      await page.screenshot({ path: `${out}/${tag}-0${i + 1}-bab-${Math.round(f * 100)}.png` });
    }
  }
  const pen = await page.$eval('.penutup', (e) => e.offsetTop);
  await page.evaluate((y) => scrollTo(0, y - 60), pen);
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${out}/${tag}-06-penutup.png` });
  const faq = await page.$eval('.faq', (e) => e.offsetTop);
  await page.evaluate((y) => scrollTo(0, y - 40), faq);
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${out}/${tag}-07-faq.png` });
  await page.evaluate(() => scrollTo(0, document.body.scrollHeight));
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${out}/${tag}-08-kaki.png` });
  await page.close();
}
await b.close();
