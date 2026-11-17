// Ukur kelancaran HP: emulasi 390x844 DPR 3 sentuh, CPU 4x, gulir bertahap; fps rata-rata, p95 waktu frame, frame > 50 ms per adegan.
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? '/home/mats/Projects/mentaribo/node_modules/playwright-core');
const [w, h] = process.env.VP ? process.env.VP.split('x').map(Number) : [390, 844];
const b = await chromium.launch({ executablePath: process.env.CHROME_PATH ?? `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
const ctx = await b.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: 3, isMobile: true, hasTouch: true });
const page = await ctx.newPage();
await page.goto((process.env.BASE ?? 'http://127.0.0.1:8080') + '/', { waitUntil: 'networkidle' });
const cdp = await ctx.newCDPSession(page);
await cdp.send('Emulation.setCPUThrottlingRate', { rate: 4 });
await page.evaluate(() => {
  window.__f = [];
  let last = performance.now();
  const loop = (now) => { window.__f.push([now - last, scrollY]); last = now; requestAnimationFrame(loop); };
  requestAnimationFrame(loop);
});
const total = await page.evaluate(() => document.documentElement.scrollHeight - innerHeight);
const step = Number(process.env.STEP ?? 24);
for (let y = 0; y < total; y += step) { await page.mouse.wheel(0, step); await page.waitForTimeout(16); }
await page.waitForTimeout(400);
const frames = await page.evaluate(() => window.__f);
const tops = await page.$$eval('.pembuka,.adegan,.penutup', (els) => els.map((e) => [e.className.split(' ').slice(0, 2).join('.'), e.offsetTop, e.offsetHeight]));
const rows = [];
for (const [name, top, ht] of tops) {
  const fr = frames.filter(([, y]) => y >= top - h * 0.3 && y < top + ht - h * 0.3 && true).map(([d]) => d).filter((d) => d < 400);
  if (fr.length < 8) continue;
  const sorted = [...fr].sort((a, b) => a - b);
  const avg = 1000 / (fr.reduce((a, c) => a + c, 0) / fr.length);
  rows.push(`${name.padEnd(14)} frame ${String(fr.length).padStart(4)} | fps ${avg.toFixed(1).padStart(5)} | p95 ${sorted[Math.floor(sorted.length * 0.95)].toFixed(1).padStart(5)} ms | >50ms ${fr.filter((d) => d > 50).length}`);
}
console.log(`${w}x${h} DPR3 CPU4x\n` + rows.join('\n'));
await b.close();
