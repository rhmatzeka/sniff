// Cek jaringan + graf audio musik: suara MATI tidak boleh meminta /musik/*; suara NYALA di bab 1 meminta lagu 1 (+ tetangga 2),
// lalu gulir ke bab 2 harus merampkan gain slot (log linearRampToValueAtTime) dan tidak pernah > 2 lagu diminta sekaligus aktif.
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? '/home/mats/Projects/mentaribo/node_modules/playwright-core');
const base = process.env.BASE ?? 'http://127.0.0.1:8080';
const b = await chromium.launch({ executablePath: process.env.CHROME_PATH ?? `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome`, args: ['--autoplay-policy=no-user-gesture-required'] });
let bad = 0;
const ok = (c, m) => { console.log(`${c ? 'ok  ' : 'GAGAL'} ${m}`); if (!c) bad++; };
async function sesi(nyala) {
  const page = await b.newPage({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  const req = [];
  page.on('request', (r) => { if (r.url().includes('/musik/')) req.push(r.url().split('/musik/')[1]); });
  await page.addInitScript(() => {
    window.__ramps = [];
    const o = AudioParam.prototype.linearRampToValueAtTime;
    AudioParam.prototype.linearRampToValueAtTime = function (v, t) { window.__ramps.push([+v.toFixed(2), +t.toFixed(2)]); return o.call(this, v, t); };
  });
  await page.goto(base + '/', { waitUntil: 'networkidle' });
  const total = await page.evaluate(() => document.documentElement.scrollHeight - innerHeight);
  const y2 = await page.$eval('.a2', (e) => e.offsetTop);
  if (nyala) { await page.click('[data-suara="1"]'); await page.waitForTimeout(1500); }
  const awal = [...req];
  const r0 = await page.evaluate(() => window.__ramps.length);
  for (let y = 0; y < y2 + 200; y += 60) { await page.mouse.wheel(0, 60); await page.waitForTimeout(8); }
  await page.waitForTimeout(3500);
  const ramps = await page.evaluate((n) => window.__ramps.slice(n), r0);
  await page.close();
  return { awal, req, ramps };
}
const mati = await sesi(false);
ok(mati.req.length === 0, `suara mati: 0 permintaan /musik/ (${mati.req.length})`);
const hid = await sesi(true);
console.log('awal:', hid.awal.join(','), '| sesudah gulir ke bab 2:', hid.req.join(','), '| ramp setelah gulir:', JSON.stringify(hid.ramps));
ok(hid.awal[0]?.startsWith('streetlight-serenade') && hid.awal.length <= 2, `bab 1: lagu pertama streetlight-serenade (+ tetangga di-unlock): ${hid.awal.join(',')}`);
const uniq = [...new Set(hid.req.map((x) => x.split('.')[0]))];
ok(uniq.join() === 'streetlight-serenade,signs-to-nowhere' || uniq.join() === 'streetlight-serenade,signs-to-nowhere,mystery-unsolved', `lagu diminta: ${uniq.join(', ')}`);
ok(uniq.length <= 3 && !uniq.includes('dark-flashes') && !uniq.includes('whats-the-angle'), 'tidak memuat lagu bab 4-5');
ok(hid.ramps.some(([v]) => v === 1) && hid.ramps.some(([v]) => v === 0), 'crossfade: satu gain ke 1, satu ke 0');
await b.close();
process.exit(bad ? 1 : 0);
