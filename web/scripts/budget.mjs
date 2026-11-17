// Gagal kalau ada halaman > 50 KB gzip (HTML + CSS + JS, gambar tidak dihitung), JS satu halaman > 10 KB gzip,
// atau ada varian gambar terkirim (dist/_astro/*.avif|webp|png) > 90 KB (AVIF 1280/1920) / 35 KB (lebar 640); cadangan WebP maks 220 KB.
import { readdirSync, readFileSync, statSync, existsSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { gzipSync } from 'node:zlib';

const PAGE_MAX = 50 * 1024;
const JS_MAX = 10 * 1024;
const IMG_MAX = 90 * 1024;
const IMG_MAX_SMALL = 35 * 1024;
// Cadangan WebP (hanya untuk browser tanpa AVIF) diberi jatah lebih longgar.
const WEBP_MAX = 220 * 1024;
const dist = new URL('../dist', import.meta.url).pathname;
const gz = (b) => gzipSync(b, { level: 9 }).length;

function* htmlFiles(dir) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) yield* htmlFiles(p);
    else if (name.endsWith('.html')) yield p;
  }
}

function external(html, attr, tag) {
  const out = [];
  for (const m of html.matchAll(new RegExp(`<${tag}\\b[^>]*\\b${attr}="(/[^"]+)"[^>]*>`, 'g'))) {
    if (tag === 'link' && !/rel="stylesheet"/.test(m[0])) continue;
    const f = join(dist, m[1]);
    if (existsSync(f)) out.push(readFileSync(f));
  }
  return out;
}

let fail = false;
const referenced = new Set();
for (const f of htmlFiles(dist)) {
  const html = readFileSync(f, 'utf8');
  const inlineJs = [...html.matchAll(/<script\b(?![^>]*\bsrc=)(?![^>]*ld\+json)[^>]*>([\s\S]*?)<\/script>/g)].map((m) => m[1]).join('\n');
  const js = Buffer.concat([Buffer.from(inlineJs), ...external(html, 'src', 'script')]);
  const css = Buffer.concat(external(html, 'href', 'link'));
  const jsGz = js.length ? gz(js) : 0;
  const total = gz(Buffer.from(html)) + (css.length ? gz(css) : 0) + (() => { const e = external(html, 'src', 'script'); return e.length ? gz(Buffer.concat(e)) : 0; })();
  for (const m of html.matchAll(/<script\b[^>]*\bsrc="\/([^"]+)"/g)) referenced.add(m[1]);
  const name = f.slice(dist.length);
  const ok = total <= PAGE_MAX && jsGz <= JS_MAX;
  if (!ok) fail = true;
  console.log(`${ok ? 'ok  ' : 'GAGAL'} ${name.padEnd(22)} halaman ${(total / 1024).toFixed(1)} KB gzip, JS ${(jsGz / 1024).toFixed(1)} KB gzip`);
}

// Chunk JS malas (dimuat dinamis, mis. musik) maks 12 KB gzip masing-masing.
function* jsAll(dir) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) yield* jsAll(p);
    else if (name.endsWith('.js')) yield p;
  }
}
for (const f of jsAll(dist)) {
  const rel = f.slice(dist.length + 1);
  if (referenced.has(rel)) continue;
  const size = gz(readFileSync(f));
  const ok = size <= 12 * 1024;
  if (!ok) fail = true;
  console.log(`${ok ? 'ok  ' : 'GAGAL'} chunk malas ${rel} ${(size / 1024).toFixed(1)} KB gzip (maks 12)`);
}
// Varian gambar terkirim. Nama berkas Astro: <stem>.<hash>_<hash>.<ext>, lebar dibaca lewat sharp.
import sharp from 'sharp';
function* imgFiles(dir) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) yield* imgFiles(p);
    else if (/\.(avif|webp)$/.test(name)) yield p;
  }
}
for (const f of imgFiles(dist)) {
  const size = statSync(f).size;
  const w = (await sharp(f).metadata()).width ?? 9999;
  const max = w <= 640 ? IMG_MAX_SMALL : f.endsWith('.webp') ? WEBP_MAX : IMG_MAX;
  const ok = size <= max;
  if (!ok) fail = true;
  if (!ok || process.env.BUDGET_VERBOSE) console.log(`${ok ? 'ok  ' : 'GAGAL'} gambar ${f.slice(dist.length + 1)} ${w}px ${(size / 1024).toFixed(1)} KB (maks ${max / 1024})`);
}
console.log('gambar: semua varian dicek');
process.exit(fail ? 1 : 0);
