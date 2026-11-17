// Pangkas lapisan transparan ke kotak isinya (alpha) supaya lapisan komposit kecil: tulis src/data/crop.json
// {nama: [kiri, atas, lebar, tinggi]} sebagai pecahan kanvas asal. Jalankan sesudah raster.mjs dan ground.mjs.
import sharp from 'sharp';
import { writeFileSync } from 'node:fs';
const dir = new URL('../src/assets/komik/', import.meta.url).pathname;
const names = ['p2-detektif-ground', 'p2-detektif-shadow', 'p2-detektif-legL', 'p2-detektif-legR', 'p2-detektif-tail', 'p2-detektif-body', 'p2-detektif-arm', 'p2-detektif-head', 'p3-interogasi-rob', 'p3-interogasi-fig', 'p3-interogasi-rface', 'p4-kenari-fig', 'p4-kenari-wing', 'p4-kenari-claw', 'p6-portret-fig', 'p6-portret-eye', 'p6-portret-hat'];
const out = {};
for (const n of names) {
  const f = `${dir}${n}.png`;
  const meta = await sharp(f).metadata();
  const { data, info } = await sharp(f).ensureAlpha().raw().toBuffer({ resolveWithObject: true });
  let x0 = info.width, y0 = info.height, x1 = 0, y1 = 0;
  for (let y = 0; y < info.height; y++) for (let x = 0; x < info.width; x++) if (data[(y * info.width + x) * 4 + 3] > 8) { if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; }
  const pad = 4;
  x0 = Math.max(0, x0 - pad); y0 = Math.max(0, y0 - pad); x1 = Math.min(info.width - 1, x1 + pad); y1 = Math.min(info.height - 1, y1 + pad);
  const w = x1 - x0 + 1, h = y1 - y0 + 1;
  await sharp(f).extract({ left: x0, top: y0, width: w, height: h }).png({ palette: true, colours: 32, compressionLevel: 9 }).toFile(f + '.tmp');
  await (await import('node:fs/promises')).rename(f + '.tmp', f);
  out[n] = [x0 / meta.width, y0 / meta.height, w / meta.width, h / meta.height].map((v) => +v.toFixed(5));
  console.log(n, out[n].join(' '));
}
writeFileSync(new URL('../src/data/crop.json', import.meta.url).pathname, JSON.stringify(out));
