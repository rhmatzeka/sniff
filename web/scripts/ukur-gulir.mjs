// Ukur kelancaran beranda: GPU asli (Vulkan), 1808x930 (layar laptop user), tunggu layar muat, rekam animasi masuk
// lalu gulir roda (atau sentuh HP=1, CPU 4x). Laporan per bab: p50/p95 waktu frame, j25 = frame > 25 ms (tersendat).
// Pakai: npx astro build && npx astro preview, lalu node scripts/ukur-gulir.mjs
// Env: BASE, VP, DPR, HP=1, TRACE=file.json, PROF=file.cpuprofile, MAXY, SPEED (px per tik roda), GAP (ms), INJECT (css)
import { createRequire } from 'node:module';
import { readFileSync, writeFileSync } from 'node:fs';
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? '/home/mats/Projects/mentaribo/node_modules/playwright-core');
const hp = !!process.env.HP;
const [w, h] = (process.env.VP ?? (hp ? '390x844' : '1808x930')).split('x').map(Number);
const b = await chromium.launch({ headless: !process.env.HEADED, executablePath: `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome`,
  args: ['--use-angle=vulkan', '--enable-features=Vulkan', '--ignore-gpu-blocklist', '--enable-gpu-rasterization', '--autoplay-policy=no-user-gesture-required'] });
const ctx = await b.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: Number(process.env.DPR ?? (hp ? 3 : 1)), isMobile: hp, hasTouch: hp });
const page = await ctx.newPage();
if (process.env.INJECT) await page.addInitScript((css) => { document.addEventListener('DOMContentLoaded', () => { const st = document.createElement('style'); st.textContent = css; document.head.append(st); }); }, readFileSync(process.env.INJECT, 'utf8'));
await page.addInitScript(() => {
  window.__f = []; let last = 0, sy = 0;
  addEventListener('scroll', () => { sy = window.scrollY; }, { passive: true, capture: true });
  const loop = (now) => { if (last) window.__f.push([now - last, sy, 0, now]); last = now; requestAnimationFrame(loop); };
  requestAnimationFrame(loop);
});
const cdp = await ctx.newCDPSession(page);
const t0 = Date.now();
await page.goto((process.env.BASE ?? 'http://127.0.0.1:4321') + '/', { waitUntil: 'load' });
await page.waitForFunction(() => !document.documentElement.classList.contains('memuat'), null, { timeout: 120000 });
const tMuat = Date.now() - t0;
if (hp) await cdp.send('Emulation.setCPUThrottlingRate', { rate: 4 });
if (process.env.TRACE) await b.startTracing(page, { path: process.env.TRACE, categories: ['devtools.timeline', 'disabled-by-default-devtools.timeline', 'disabled-by-default-devtools.timeline.frame', 'viz', 'gpu', 'cc', 'benchmark'] });
if (process.env.PROF) { await cdp.send('Profiler.enable'); await cdp.send('Profiler.setSamplingInterval', { interval: 200 }); await cdp.send('Profiler.start'); }
const mulaiMasuk = await page.evaluate(() => performance.now());
await page.waitForTimeout(Number(process.env.MASUK ?? 3500)); // animasi masuk
const mulaiGulir = await page.evaluate(() => performance.now());
const total = Math.min(Number(process.env.MAXY ?? 1e9), await page.evaluate(() => document.documentElement.scrollHeight - innerHeight));
const speed = Number(process.env.SPEED ?? 100), gap = Number(process.env.GAP ?? 50);
if (hp) {
  // gulir sentuh mentah: tarik jari berulang
  let y = 0;
  while (await page.evaluate(() => scrollY) < total - 5 && y < 400) {
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: w / 2, y: h * 0.8 }] });
    for (let i = 1; i <= 10; i++) { await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: w / 2, y: h * 0.8 - i * h * 0.05 }] }); await page.waitForTimeout(16); }
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await page.waitForTimeout(120); y++;
  }
} else {
  await page.mouse.move(w * 0.5, h * 0.5);
  let n = 0;
  while (await page.evaluate(() => scrollY) < total - 5 && n < 2000) {
    await page.mouse.wheel(0, speed); n++;
    if (n % 7 === 0) await page.mouse.move(w * (0.3 + 0.4 * Math.random()), h * (0.3 + 0.4 * Math.random()), { steps: 3 });
    await page.waitForTimeout(gap);
  }
}
await page.waitForTimeout(800);
if (process.env.TRACE) await b.stopTracing();
if (process.env.PROF) { const { profile } = await cdp.send('Profiler.stop'); writeFileSync(process.env.PROF, JSON.stringify(profile)); }
const data = await page.evaluate(() => {
  const bagian = [...document.querySelectorAll('.pmb, section.pt, .ak-merah, .kaki-hitam, footer')].map((e) => ({ n: (e.className.baseVal ?? e.className).split(' ').slice(0, 2).join('.') + (e.dataset.bab ? '#' + e.dataset.bab : ''), y: e.getBoundingClientRect().top + scrollY }));
  return { f: window.__f, bagian };
});
const bag = data.bagian.sort((a, b2) => a.y - b2.y);
const nama = (y) => { let n = 'atas'; for (const s of bag) if (y + h * 0.5 >= s.y) n = s.n; return n; };
const stat = (arr) => { const s = [...arr].sort((a, b2) => a - b2); return { n: s.length, p50: s[Math.floor(s.length * 0.5)]?.toFixed(1), p95: s[Math.floor(s.length * 0.95)]?.toFixed(1), max: s.at(-1)?.toFixed(0), j25: s.filter((x) => x > 25).length, j50: s.filter((x) => x > 50).length }; };
const masuk = data.f.filter(([, , , t]) => t >= mulaiMasuk && t < mulaiGulir).map(([d]) => d);
console.log(`muat ${tMuat} ms; VP ${w}x${h}${hp ? ' HP' : ''}`);
console.log('MASUK   ', JSON.stringify(stat(masuk)));
const per = new Map();
for (const [d, y, , t] of data.f) { if (t < mulaiGulir) continue; const k = nama(y); (per.get(k) ?? per.set(k, []).get(k)).push(d); }
let semua = [];
for (const [k, v] of per) { console.log(k.padEnd(18), JSON.stringify(stat(v))); semua = semua.concat(v); }
console.log('TOTAL GULIR', JSON.stringify(stat(semua)));
console.log('TERPANJANG', data.f.filter(([, , , t]) => t >= mulaiGulir).sort((a, b2) => b2[0] - a[0]).slice(0, 6).map(([d, y]) => `${d.toFixed(0)}ms@${Math.round(y)}(${nama(y)})`).join(' '));
if (process.env.OUT) writeFileSync(process.env.OUT, JSON.stringify(data));
await b.close();
