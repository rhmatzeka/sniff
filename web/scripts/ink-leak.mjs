// Cek kebocoran tinta: gulir seluruh halaman per 0,05 viewport (maju lalu mundur, plus gulir cepat) di beberapa ukuran.
// 1) elemen tinta (.tinta-k, .lip, .tetes) yang transisinya tidak aktif harus visibility:hidden atau di luar viewport;
// 2) tidak boleh ada pita hitam selebar >= 90% dengan tepi atas lurus dan tepi bawah lurus di dalam viewport.
// Env: SHOTS (simpan frame pelanggaran ke folder ini dengan awalan TAG), VPS="1440x900,390x844".
import { createRequire } from 'node:module';
import sharp from 'sharp';
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? '/home/mats/Projects/mentaribo/node_modules/playwright-core');
const base = process.env.BASE ?? 'http://127.0.0.1:8080';
const vps = (process.env.VPS ?? '1440x900,1280x720,1920x1080,390x844,360x800').split(',').map((s) => s.split('x').map(Number));
const b = await chromium.launch({ executablePath: process.env.CHROME_PATH ?? `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
let bad = 0;
function band(raw, w, h) {
  const fr = [];
  for (let y = 0; y < h; y++) { let k = 0; for (let x = 0; x < w; x++) { const o = (y * w + x) * 3; if (raw[o] < 28 && raw[o + 1] < 28 && raw[o + 2] < 28) k++; } fr.push(k / w); }
  for (let y = 2; y < h - 3; y++) {
    if (fr[y] >= 0.9 && fr[y - 1] <= 0.5 && fr[y + 1] >= 0.9) {
      let e = y; while (e < h && fr[e] > 0.5) e++;
      if (e < h - 1 && fr[e - 1] - fr[e] >= 0.4 && e - y >= 3) return [y, e];
    }
  }
  return null;
}
for (const [w, h] of vps) {
  const mob = w < 900;
  const page = await b.newPage({ viewport: { width: w, height: h }, hasTouch: mob, isMobile: mob });
  await page.goto(base + '/', { waitUntil: 'networkidle' });
  const total = await page.evaluate(() => document.documentElement.scrollHeight - innerHeight);
  const step = Math.round(h * 0.05);
  let n = 0, leaks = 0, bands = 0, first = '';
  const ys = [];
  for (let y = 0; y <= total; y += step) ys.push(y);
  for (let y = total; y >= 0; y -= step * 3) ys.push(y); // mundur, lebih kasar
  for (let y = 0; y <= total; y += h * 1.3) ys.push(y); // lompatan cepat
  for (const y of ys) {
    await page.evaluate((v) => scrollTo(0, v), y);
    await page.waitForTimeout(110);
    const st = await page.evaluate(() => {
      const out = [];
      const vh = innerHeight;
      const w = document.querySelector('.wipe'), k = document.querySelector('.wink');
      const wr = w.getBoundingClientRect();
      const act = wr.bottom > 0 && wr.top < vh; // sapuan hanya boleh tampak saat panggungnya di viewport
      const r = k.getBoundingClientRect(), c = getComputedStyle(k);
      const inView = r.bottom > 1 && r.top < vh - 1 && r.height > 0;
      const as = document.querySelectorAll('.adegan'); const top0 = as[0].getBoundingClientRect().top, bot0 = as[as.length - 1].getBoundingClientRect().bottom;
      const inScenes = top0 <= 0 && bot0 >= vh; // hero gelap dan penutup gelap memang hitam penuh
      out.push({ inScenes, cls: 'wink', scene: 'wipe', zs: 0, vis: c.visibility, inView, active: act, wipeAct: act });
      // tinta lama tidak boleh ada lagi
      for (const el of document.querySelectorAll('.tinta-k,.lip,.zpin,.zwrap')) out.push({ cls: el.className, scene: 'sisa', zs: 0, vis: 'visible', inView: true, active: false });
      return out;
    });
    n++;
    const bl = st.filter((s) => s.inView && s.vis !== 'hidden' && !s.active);
    const buf = await page.screenshot();
    const sm = await sharp(buf).resize(48, 60, { fit: 'fill' }).removeAlpha().raw().toBuffer();
    const bd = st.some((x) => x.wipeAct) || !st[0].inScenes ? null : band(sm, 48, 60);
    if (bl.length || bd) {
      if (bl.length) leaks++;
      if (bd) bands++;
      if (!first) first = `y=${y} ${bl.map((s) => `${s.scene}.${s.cls}:zs${s.zs.toFixed(2)}`).join(',')} ${bd ? 'pita ' + bd : ''}`;
      if (process.env.SHOTS && (leaks + bands) <= 6) await sharp(buf).toFile(`${process.env.SHOTS}/${process.env.TAG ?? 'ink-leak'}-${w}x${h}-${String(y).padStart(5, '0')}.png`);
    }
  }
  console.log(`${leaks || bands ? 'GAGAL' : 'ok   '} ${w}x${h}: ${n} langkah, ink di luar transisi ${leaks}, pita hitam ${bands} ${first}`);
  if (leaks || bands) bad++;
  await page.close();
}
await b.close();
process.exit(bad ? 1 : 0);
