// Membuat public/og/*.png (1200x630) dari HTML + font DM Serif Display lewat Chromium, lalu mengecilkan dengan sharp.
// Pakai: PLAYWRIGHT_CORE=/path/ke/node_modules/playwright-core CHROME_PATH=/path/chrome node scripts/og.mjs
import { createRequire } from 'node:module';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import sharp from 'sharp';

const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? 'playwright-core');
const font = 'data:font/woff2;base64,' + readFileSync(new URL('../public/fonts/dmserif-display.v2.woff2', import.meta.url)).toString('base64');
const out = new URL('../public/og/', import.meta.url).pathname;
mkdirSync(out, { recursive: true });

const vonis = [
  ['aman', 'Aman', '#1E6B47', 'Tidak ditemukan tanda bahaya saat dicek'],
  ['hati-hati', 'Hati-hati', '#8a5a00', 'Ada hal yang perlu diwaspadai'],
  ['bahaya', 'Bahaya', '#C82924', 'Agent ini menunjukkan perilaku berbahaya'],
  ['tidak-bisa-dites', 'Tidak bisa dites', '#4A4040', 'Agent tidak membalas, belum bisa dinilai'],
];

const html = (label, warna, teks) => `<!doctype html><meta charset=utf-8><style>
@font-face{font-family:B;src:url(${font})}
*{box-sizing:border-box}
body{margin:0;width:1200px;height:630px;background:#F2E8D5 radial-gradient(rgba(89,34,35,.2) 1.6px,transparent 2px) 0 0/14px 14px;font-family:B;color:#141010;position:relative;overflow:hidden}
.bar{position:absolute;left:0;top:0;right:0;height:96px;background:#141010;color:#F2E8D5;font-size:54px;letter-spacing:.06em;padding:18px 60px}
.bar i{color:#C82924;font-style:normal}
.frame{position:absolute;left:60px;right:60px;top:150px;bottom:60px;border:10px solid #141010;box-shadow:14px 14px 0 #141010;background:#F2E8D5;padding:50px 60px}
h1{margin:0;font-weight:400;font-size:${label.length > 9 ? 120 : 200}px;line-height:1;letter-spacing:.05em;color:${warna};border:14px solid ${warna};display:inline-block;padding:0 .25em;transform:rotate(-4deg);text-transform:uppercase;white-space:nowrap}
p{font-family:system-ui,sans-serif;font-weight:700;font-size:38px;margin:40px 0 0}
</style><div class=bar>CEK <i>AGENT</i></div><div class=frame><h1>${label}</h1><p>${teks}</p></div>`;

const browser = await chromium.launch({ executablePath: process.env.CHROME_PATH });
const page = await browser.newPage({ viewport: { width: 1200, height: 630 } });
for (const [slug, label, warna, teks] of vonis) {
  await page.setContent(html(label, warna, teks));
  await page.evaluate(() => document.fonts.ready);
  const png = await page.screenshot({ type: 'png' });
  const small = await sharp(png).png({ palette: true, colors: 32, compressionLevel: 9 }).toBuffer();
  writeFileSync(`${out}${slug}.png`, small);
  console.log(slug, small.length);
}
await browser.close();
