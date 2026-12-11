// Tanah panel pembuka: bagian bawah p2-detective-bg (putih + garis kecepatan) sebagai lapisan sendiri, atas transparan.
// Dijalankan sesudah raster.mjs.
import sharp from 'sharp';
const dir = new URL('../src/assets/comic/', import.meta.url).pathname;
const src = sharp(dir + 'p2-detective-bg.png');
const { width, height } = await src.metadata();
const y0 = Math.round(height * 0.648);
const bottom = await sharp(dir + 'p2-detective-bg.png').extract({ left: 0, top: y0, width, height: height - y0 }).toBuffer();
await sharp({ create: { width, height, channels: 4, background: { r: 0, g: 0, b: 0, alpha: 0 } } }).composite([{ input: bottom, left: 0, top: y0 }]).png({ palette: true, colours: 24, compressionLevel: 9 }).toFile(dir + 'p2-detective-ground.png');
console.log('p2-detective-ground', y0);
