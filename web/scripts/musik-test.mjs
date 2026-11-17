// Tes render offline musik (OfflineAudioContext): tidak senyap, tidak clipping (puncak <= 0.95), jumlah suara <= 24.
import { createRequire } from 'node:module';
import { readdirSync } from 'node:fs';
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? '/home/mats/Projects/mentaribo/node_modules/playwright-core');
const base = process.env.BASE ?? 'http://127.0.0.1:8080';
const dir = new URL('../dist/_astro/', import.meta.url).pathname;
const chunk = readdirSync(dir).find((f) => f.startsWith('musik.') && f.endsWith('.js'));
if (!chunk) { console.error('chunk musik tidak ada'); process.exit(1); }
const b = await chromium.launch({ executablePath: process.env.CHROME_PATH ?? `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
const page = await b.newPage();
await page.goto(base + '/', { waitUntil: 'load' });
const res = await page.evaluate(async (url) => {
  const m = await import(url);
  const out = [];
  for (const scene of [1, 2, 3, 4, 5]) {
    const sr = 44100, secs = 8;
    const ctx = new OfflineAudioContext(2, sr * secs, sr);
    const eng = m.createEngine(ctx);
    eng.setScene(scene);
    eng.schedule(0, secs);
    for (const [n, t] of [['whoosh', 1], ['phone', 2], ['glitch', 3], ['chirp', 4], ['thud', 5]]) eng.sfx(n, t);
    const buf = await ctx.startRendering();
    let peak = 0, sum = 0, n = 0;
    for (let c = 0; c < 2; c++) { const d = buf.getChannelData(c); for (let i = 0; i < d.length; i++) { const v = Math.abs(d[i]); if (v > peak) peak = v; sum += d[i] * d[i]; n++; } }
    out.push({ scene, peak, rms: Math.sqrt(sum / n), voices: eng.voices() });
  }
  return out;
}, `${base}/_astro/${chunk}`);
let bad = 0;
for (const r of res) {
  const ok = r.peak <= 0.95 && r.rms > 0.003 && r.voices <= 24;
  if (!ok) bad++;
  console.log(`${ok ? 'ok  ' : 'GAGAL'} adegan ${r.scene}: puncak ${r.peak.toFixed(3)}, rms ${r.rms.toFixed(4)}, suara ${r.voices}`);
}
await b.close();
process.exit(bad ? 1 : 0);
