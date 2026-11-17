import { writeFileSync } from 'node:fs';
import * as S from './scenes.mjs';
const out = new URL('../../src/assets/komik/svg', import.meta.url).pathname;
const only = process.argv[2];
const mods = { 'p0-kabut': 'p0', 'p1-kota': 'p1', 'p1-inset-hp': 'p1hp', 'p2-detektif': 'p2', 'p2-inset-wajah': 'p2inset', 'p5-potret': 'p5', 'p3-interogasi': 'p3', 'p4-kenari': 'p4' };
for (const [name, fn] of Object.entries(mods)) {
  if ((only && only !== name) || !S[fn]) continue;
  const s = S[fn]();
  writeFileSync(`${out}/${name}.svg`, s);
  console.log(name, s.length);
}
