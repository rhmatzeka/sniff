// Rasterkan sumber SVG (src/assets/comic/svg) jadi PNG 1600 px lebar di src/assets/comic.
// Gambar asli (png/jpg/webp dengan nama sama) menimpa hasil ini: lihat README.md.
import sharp from 'sharp';
import { readdirSync } from 'node:fs';
const dir = new URL('../src/assets/comic/', import.meta.url).pathname;
for (const f of readdirSync(dir + 'svg').filter((x) => x.endsWith('.svg'))) {
  const stem = f.slice(0, -4);
  await sharp(dir + 'svg/' + f, { density: 144 }).resize({ width: 1920 }).png({ palette: true, colours: 24, compressionLevel: 9 }).toFile(`${dir}${stem}.png`);
  console.log(stem);
}
