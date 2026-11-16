// Gagal kalau ada halaman > 50 KB gzip (HTML + CSS + JS), JS satu halaman > 10 KB gzip,
// atau chunk imersif (JS yang dimuat dinamis, tidak ada di HTML) > 250 KB gzip.
import { readdirSync, readFileSync, statSync, existsSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { gzipSync } from 'node:zlib';

const PAGE_MAX = 50 * 1024;
const JS_MAX = 10 * 1024;
const IMMERSIVE_MAX = 250 * 1024;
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

// Chunk imersif: semua .js di dist yang tidak dipasang langsung oleh HTML mana pun.
function* jsFiles(dir) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) yield* jsFiles(p);
    else if (name.endsWith('.js')) yield p;
  }
}
let immersive = 0;
const parts = [];
for (const f of jsFiles(dist)) {
  const rel = f.slice(dist.length + 1);
  if (referenced.has(rel)) continue;
  const size = gz(readFileSync(f));
  immersive += size;
  parts.push(`${rel} ${(size / 1024).toFixed(1)} KB`);
}
if (parts.length) {
  const ok = immersive <= IMMERSIVE_MAX;
  if (!ok) fail = true;
  console.log(`${ok ? 'ok  ' : 'GAGAL'} chunk imersif (${parts.join(', ')}): ${(immersive / 1024).toFixed(1)} KB gzip dari maks 250 KB`);
}
process.exit(fail ? 1 : 0);
