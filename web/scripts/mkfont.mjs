// Membuat public/fonts/dmserif-display.v2.woff2 dari TTF DM Serif Display (OFL):
// membuang tabel yang tidak dipakai (GPOS, GSUB, kern, dll) lalu membungkus WOFF2 (tanpa transform glyf).
// Pakai: node scripts/mkfont.mjs /path/DMSerifDisplay-Regular.ttf
import { readFileSync, writeFileSync } from 'node:fs';
import { brotliCompressSync, constants } from 'node:zlib';

const src = readFileSync(process.argv[2]);
const KEEP = ['cmap', 'head', 'hhea', 'hmtx', 'maxp', 'name', 'OS/2', 'post', 'glyf', 'loca'];
const ORDER = ['cmap', 'head', 'hhea', 'maxp', 'hmtx', 'name', 'OS/2', 'post', 'glyf', 'loca'];
const KNOWN = ['cmap', 'head', 'hhea', 'hmtx', 'maxp', 'name', 'OS/2', 'post', 'cvt ', 'fpgm', 'glyf', 'loca', 'prep'];
const n = src.readUInt16BE(4);
const tables = {};
for (let i = 0; i < n; i++) {
  const o = 12 + i * 16;
  const tag = src.toString('latin1', o, o + 4);
  const off = src.readUInt32BE(o + 8), len = src.readUInt32BE(o + 12);
  if (KEEP.includes(tag)) tables[tag] = Buffer.from(src.subarray(off, off + len));
}
// post: format 3 (tanpa nama glyph)
if (tables.post) { const p = tables.post.subarray(0, 32); p.writeUInt32BE(0x00030000, 0); tables.post = Buffer.from(p); }
const base128 = (v) => { const b = []; do { b.unshift(v & 127); v >>>= 7; } while (v); return Buffer.from(b.map((x, i) => (i < b.length - 1 ? x | 128 : x))); };
const dir = [], data = [];
let total = 12 + ORDER.length * 16;
for (const tag of ORDER) {
  const t = tables[tag];
  const idx = KNOWN.indexOf(tag);
  const glyfLoca = tag === 'glyf' || tag === 'loca';
  dir.push(Buffer.from([idx | (glyfLoca ? 3 << 6 : 0)]), base128(t.length));
  // glyf/loca tanpa transform (versi 3): spesifikasi WOFF2 melarang transformLength di sini.
  data.push(t);
  total += (t.length + 3) & ~3;
}
const comp = brotliCompressSync(Buffer.concat(data), { params: { [constants.BROTLI_PARAM_QUALITY]: 11, [constants.BROTLI_PARAM_LGWIN]: 22 } });
const d = Buffer.concat(dir);
const head = Buffer.alloc(48);
head.write('wOF2', 0, 'latin1');
head.writeUInt32BE(0x00010000, 4);
head.writeUInt32BE(48 + d.length + comp.length + ((4 - ((48 + d.length + comp.length) % 4)) % 4), 8);
head.writeUInt16BE(ORDER.length, 12);
head.writeUInt32BE(total, 16);
head.writeUInt32BE(comp.length, 20);
head.writeUInt16BE(1, 24);
let out = Buffer.concat([head, d, comp]);
out = Buffer.concat([out, Buffer.alloc((4 - (out.length % 4)) % 4)]);
writeFileSync(new URL('../public/fonts/dmserif-display.v2.woff2', import.meta.url), out);
console.log(out.length, 'byte');
