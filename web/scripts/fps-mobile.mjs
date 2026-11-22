// Ukur kelancaran: emulasi sentuh DPR 3 (VP=360x800 dst), CPU 4x, gulir bertahap; fps rata-rata, p95 waktu frame, frame > 50 ms per adegan.
// Env: VP, DPR, DESK=1 (tanpa emulasi HP), REPS (median beberapa putaran), ONLY (selector satu adegan), INJECT (css uji), STEP.
import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? '/home/mats/Projects/mentaribo/node_modules/playwright-core');
const [w, h] = process.env.VP ? process.env.VP.split('x').map(Number) : [390, 844];
const b = await chromium.launch({ executablePath: process.env.CHROME_PATH ?? `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
const ctx = await b.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: Number(process.env.DPR ?? 3), isMobile: !process.env.DESK, hasTouch: !process.env.DESK });
const page = await ctx.newPage();
if (process.env.INJECT) await page.addInitScript((css) => { document.addEventListener('DOMContentLoaded', () => { const st = document.createElement('style'); st.textContent = css; document.head.append(st); }); }, readFileSync(process.env.INJECT, 'utf8'));
if (process.env.INJECTJS) await page.addInitScript(readFileSync(process.env.INJECTJS, 'utf8'));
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
const sel = process.env.ONLY;
const reps = Number(process.env.REPS ?? 1);
const med = (a) => [...a].sort((x, y) => x - y)[Math.floor(a.length / 2)];
const acc = new Map();
for (let r = 0; r < reps; r++) {
  await page.evaluate(() => scrollTo(0, 0)); await page.waitForTimeout(600);
  let y0 = 0, y1 = total;
  if (sel) { [y0, y1] = await page.$eval(sel, (e, hh) => [Math.max(0, e.offsetTop - hh * 0.3), e.offsetTop + e.offsetHeight], h); for (let y = 0; y < y0; y += 120) { await page.mouse.wheel(0, 120); await page.waitForTimeout(6); } await page.waitForTimeout(800); }
  await page.evaluate(() => { window.__f.length = 0; });
  for (let y = y0; y < y1; y += step) { await page.mouse.wheel(0, step); await page.waitForTimeout(16); }
  await page.waitForTimeout(400);
  const frames = await page.evaluate(() => window.__f);
  const tops = await page.$$eval('.pembuka,.adegan,.penutup', (els) => els.map((e) => [e.className.split(' ').slice(0, 2).join('.'), e.offsetTop, e.offsetHeight]));
  for (const [name, top, ht] of tops) {
    const fr = frames.filter(([, y]) => y >= top - h * 0.3 && y < top + ht - h * 0.3).map(([d]) => d).filter((d) => d < 400);
    if (fr.length < 8) continue;
    const sorted = [...fr].sort((a, b) => a - b);
    if (process.env.DUMP) console.log(name, 'lambat di', frames.filter(([d, y]) => d > 40 && d < 400 && y >= top - h * 0.3 && y < top + ht - h * 0.3).map(([d, y]) => `${Math.round((y - top) / h * 100)}vh:${Math.round(d)}`).join(' '));
    const o = acc.get(name) ?? { fps: [], p95: [], bad: [] };
    o.fps.push(1000 / (fr.reduce((a, c) => a + c, 0) / fr.length)); o.p95.push(sorted[Math.floor(sorted.length * 0.95)]); o.bad.push(fr.filter((d) => d > 50).length);
    acc.set(name, o);
  }
}
console.log(`${w}x${h} DPR${process.env.DPR ?? 3} CPU4x reps=${reps} (median)`);
for (const [name, o] of acc) console.log(`${name.padEnd(14)} fps ${med(o.fps).toFixed(1).padStart(5)} | p95 ${med(o.p95).toFixed(1).padStart(5)} ms | >50ms ${med(o.bad)}`);
await b.close();
