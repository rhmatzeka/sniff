// Ikon situs dari logo hidung (Hidung.astro): favicon.svg, favicon.ico (16/32/48), apple-touch-icon.png (180),
// icon-192.png, icon-512.png (logo persegi untuk Google/Organization), site.webmanifest. Jalankan: node scripts/ikon.mjs
import sharp from 'sharp';
import { writeFileSync } from 'node:fs';
const OUT = new URL('../public/', import.meta.url);
const hidung = `<path fill="#9E1B1B" d="M32 52c-5 0-8-3-12-6C11 41 5 35 5 26 5 16 16 11 32 11s27 5 27 15c0 9-6 15-15 20-4 3-7 6-12 6z"/><ellipse cx="22" cy="19" rx="8" ry="3.2" fill="#F4D9D2" opacity=".55" transform="rotate(-12 22 19)"/><path fill="#141414" d="M13 31c5-5 14-3 15 3-3 0-5 2-6 5-5-1-9-4-9-8zM51 31c-5-5-14-3-15 3 3 0 5 2 6 5 5-1 9-4 9-8z"/><path d="M32 40v9" stroke="#141414" stroke-width="3" stroke-linecap="round"/>`;
const polos = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">${hidung}</svg>`;
// ikon berlatar kertas (apple/android/Google): hidung 72% di tengah, latar penuh tanpa sudut transparan
const berlatar = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" fill="#EFEDE8"/><g transform="translate(32 32) scale(.78) translate(-32 -31)">${hidung}</g></svg>`;
writeFileSync(new URL('favicon.svg', OUT), polos + '\n');
const png = (svg, n) => sharp(Buffer.from(svg), { density: Math.ceil((72 * n) / 64) * 2 }).resize(n, n).png({ compressionLevel: 9 }).toBuffer();
await sharp(await png(berlatar, 180)).toFile(new URL('apple-touch-icon.png', OUT).pathname);
await sharp(await png(berlatar, 192)).toFile(new URL('icon-192.png', OUT).pathname);
await sharp(await png(berlatar, 512)).toFile(new URL('icon-512.png', OUT).pathname);
// ICO berisi PNG (didukung semua browser modern dan crawler favicon Google, kelipatan 48 px)
const ukuran = [16, 32, 48];
const isi = await Promise.all(ukuran.map((n) => png(polos, n)));
const kepala = Buffer.alloc(6 + 16 * isi.length);
kepala.writeUInt16LE(0, 0); kepala.writeUInt16LE(1, 2); kepala.writeUInt16LE(isi.length, 4);
let ofs = kepala.length;
isi.forEach((b, i) => {
  const o = 6 + 16 * i, n = ukuran[i];
  kepala.writeUInt8(n, o); kepala.writeUInt8(n, o + 1); kepala.writeUInt8(0, o + 2); kepala.writeUInt8(0, o + 3);
  kepala.writeUInt16LE(1, o + 4); kepala.writeUInt16LE(32, o + 6); kepala.writeUInt32LE(b.length, o + 8); kepala.writeUInt32LE(ofs, o + 12);
  ofs += b.length;
});
writeFileSync(new URL('favicon.ico', OUT), Buffer.concat([kepala, ...isi]));
writeFileSync(new URL('site.webmanifest', OUT), JSON.stringify({
  name: 'Sniff: Cek AI Agent', short_name: 'Sniff', start_url: '/', display: 'browser', lang: 'id',
  background_color: '#EFEDE8', theme_color: '#EFEDE8',
  icons: [{ src: '/icon-192.png', sizes: '192x192', type: 'image/png' }, { src: '/icon-512.png', sizes: '512x512', type: 'image/png' }],
}, null, 2) + '\n');
console.log('ikon ditulis');
