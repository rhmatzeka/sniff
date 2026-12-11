// Menulis SVG per lapisan: penanda <!--L:nama--> dalam isi SVG memisahkan lapisan (urutan gambar = urutan tumpuk).
import { writeFileSync, readdirSync, unlinkSync } from 'node:fs';
import { defs } from './lib.mjs';
import * as S from './scenes.mjs';
import { setInkW } from './lib.mjs';
const out = new URL('../../src/assets/comic/svg/', import.meta.url).pathname;
const mods = { 'p0-fog': 'p0', 'p1-city': 'p1', 'p1-inset-phone': 'p1hp', 'p2-detective': 'p2', 'p2-inset-face': 'p2inset', 'p3-interrogation': 'p3', 'p4-canary': 'p4', 'p5-portrait': 'p5', 'p5-inset-eye': 'p5mata', 'p6-portrait': 'p6' };
// gaya halus: kontur lebih tipis, arsir lebih rapat (kecuali kabut dan kota yang sudah cocok)
const fine = new Set(['p1-inset-phone', 'p2-detective', 'p2-inset-face', 'p3-interrogation', 'p4-canary', 'p5-portrait', 'p5-inset-eye', 'p6-portrait']);
for (const f of readdirSync(out)) unlinkSync(out + f);
for (const [name, fn] of Object.entries(mods)) {
  setInkW(fine.has(name) ? 0.62 : 1);
  let s = S[fn]();
  if (fine.has(name)) s = s.replace(/url\(#h\)/g, 'url(#hf)').replace(/url\(#hd\)/g, 'url(#hdf)').replace(/url\(#hx\)/g, 'url(#hxf)');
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
// rangka kaki pembuka: potongan SVG untuk Legs.astro (pola arsir diberi awalan kk- supaya id unik di halaman)
setInkW(0.62);
{
  const k = S.kakiRig();
  const pre = (t) => t.replace(/url\(#(\w+)\)/g, 'url(#kk-$1)').replace(/url\(#kk-h\)/g, 'url(#kk-hf)');
  const d = defs().replace(/id="(\w+)"/g, 'id="kk-$1"');
  // titik kontak sepatu: titik terendah bentuk sepatu saat rata, diputar jinjit, dan diputar mendarat-tumit
  const pts = [...k.dekat.shoe.matchAll(/d="([^"]+)"/g)].flatMap((m) => [...m[1].matchAll(/(-?[\d.]+) (-?[\d.]+)/g)].map((q) => [+q[1], +q[2]]));
  const terendah = (deg) => { const r = (deg * Math.PI) / 180; let best = null, by = -Infinity; for (const [x, y] of pts) { const ry = x * Math.sin(r) + y * Math.cos(r); if (ry > by) { by = ry; best = [x, y]; } } return best; };
  const rig = { ...S.RIG, sol: Math.max(...pts.map((p) => p[1])), toe: terendah(S.RIG.jinjit), heel: terendah(S.RIG.tumit) };
  console.log('kontak sepatu', JSON.stringify({ sol: rig.sol, toe: rig.toe, heel: rig.heel }));
  const out2 = { defs: d, fig: S.FIG, rig, kontak: pre(k.kontak), dekat: Object.fromEntries(Object.entries(k.dekat).map(([n, v]) => [n, pre(v)])), jauh: Object.fromEntries(Object.entries(k.jauh).map(([n, v]) => [n, pre(v)])) };
  writeFileSync(new URL('../../src/data/leg-rig.json', import.meta.url).pathname, JSON.stringify(out2));
  console.log('kaki-rig', JSON.stringify(out2).length >> 10, 'KB');
}
