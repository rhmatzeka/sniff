// Menulis SVG per lapisan: penanda <!--L:nama--> dalam isi SVG memisahkan lapisan (urutan gambar = urutan tumpuk).
import { writeFileSync, readdirSync, unlinkSync } from 'node:fs';
import * as S from './scenes.mjs';
const out = new URL('../../src/assets/komik/svg/', import.meta.url).pathname;
const mods = { 'p0-kabut': 'p0', 'p1-kota': 'p1', 'p1-inset-hp': 'p1hp', 'p2-detektif': 'p2', 'p2-inset-wajah': 'p2inset', 'p3-interogasi': 'p3', 'p4-kenari': 'p4', 'p5-potret': 'p5', 'p5-inset-mata': 'p5mata' };
for (const f of readdirSync(out)) unlinkSync(out + f);
for (const [name, fn] of Object.entries(mods)) {
  const s = S[fn]();
  const i = s.indexOf('</defs>') + 7, j = s.lastIndexOf('</svg>');
  const head = s.slice(0, i), body = s.slice(i, j);
  const parts = body.split(/<!--L:(\w+)-->/);
  const layers = [['bg', parts[0]]];
  for (let k = 1; k < parts.length; k += 2) layers.push([parts[k], parts[k + 1]]);
  for (const [n, b] of layers) {
    if (!b.trim()) continue;
    const file = layers.length === 1 ? `${name}` : `${name}-${n}`;
    writeFileSync(`${out}${file}.svg`, head + b + '</svg>');
    console.log(file, (head.length + b.length) >> 10, 'KB');
  }
}
