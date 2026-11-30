// Membuat aset penanda gulir tinta: public/komik/jempol-tinta-v1.webp
// Lembar sprite 4 frame (kolom, "mendidih": tepi + tekstur bergetar tiap frame) x 2 varian (baris), seperti santionispirits:
//   0 = goresan kuas tinta hitam meruncing (dipakai di latar terang/kertas dan merah)
//   1 = pil merah bergaris tinta + arsiran + kilau (dipakai di latar gelap)
// Digambar per piksel di 8x lalu diperkecil ke 3x (anti-alias), gaya cetak komik: sapuan kuas kering, arsiran
// diagonal di sisi bayangan, kilau krem, butiran kertas, garis tinta tebal-tipis + cipratan kecil.
// Pakai: node scripts/jempol.mjs [--pratinjau out.png]
import sharp from 'sharp';
import { fileURLToPath } from 'node:url';

const W = 28, H = 124, R = 8, OUT = 3, FRAME = 4;
const w = W * R, h = H * R;

const rng = (seed) => { let s = seed >>> 0 || 1; return () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; }; };
// value noise 2D dengan ukuran sel terpisah untuk x dan y (sel y besar = garis memanjang seperti sapuan kuas)
function noise(seed, cx, cy = cx) {
  const r = rng(seed), gw = Math.ceil(W / cx) + 4, gh = Math.ceil(H / cy) + 4;
  const g = Float32Array.from({ length: gw * gh }, () => r() * 2 - 1);
  return (x, y) => {
    const fx = x / cx + 1, fy = y / cy + 1, ix = Math.floor(fx), iy = Math.floor(fy);
    const tx = fx - ix, ty = fy - iy, sx = tx * tx * (3 - 2 * tx), sy = ty * ty * (3 - 2 * ty);
    const a = g[iy * gw + ix], b = g[iy * gw + ix + 1], c = g[(iy + 1) * gw + ix], d = g[(iy + 1) * gw + ix + 1];
    return a + (b - a) * sx + (c - a) * sy + (a - b - c + d) * sx * sy;
  };
}
const mix = (a, b, t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
const klem = (v) => Math.min(1, Math.max(0, v));

const VARIAN = [
  null, // goresan kuas, lihat kuasTinta()
  { isi: [190, 24, 32], gelap: [132, 10, 20], terang: [228, 74, 66], arsir: [88, 6, 12], tinta: [20, 16, 16], kilau: [252, 236, 224] },
];

// bentuk dasar sama untuk semua frame (sedikit miring + menyempit ke bawah, tidak simetris sempurna)
const ATAS = 9, BAWAH = 115;
const lebar = (y) => 8.4 - 0.8 * klem((y - ATAS) / (BAWAH - ATAS));
const tengah = (y) => W / 2 + 0.55 * Math.sin(y * 0.045 + 0.6);
const kuas = noise(11, 0.75, 14), kuas2 = noise(12, 1.6, 30), butir = rng(99);

// goresan kuas tinta: tebal di tengah, meruncing membulat di kedua ujung, sedikit melengkung, serat kuas kering
// (celah tembus) makin banyak di ujung dan tepi, kilap tinta samar di kiri, cipratan kecil
function kuasTinta(f) {
  const tepi1 = noise(700 + f, 5), tepi2 = noise(800 + f, 1.8), serat = noise(21, 0.55, 16), serat2 = noise(22, 1.3, 40);
  const getar = noise(900 + f, 4), r = rng(1000 + f);
  const A = 7, B = 117, L = B - A;
  const ciprat = Array.from({ length: 5 }, () => {
    const t = 0.08 + r() * 0.84, y = A + t * L, sisi = r() < 0.5 ? -1 : 1;
    return [W / 2 + sisi * (5.6 + r() * 2.2), y, 0.3 + r() * 0.45];
  });
  const px = Buffer.alloc(w * h * 4);
  for (let j = 0; j < h; j++) {
    const y = (j + 0.5) / R, t = (y - A) / L;
    const tt = klem(t);
    const hw = 4.7 * Math.pow(Math.sin(Math.PI * tt), 0.4) * (1 + 0.07 * Math.sin(tt * 6.3 + 1));
    const cx = W / 2 + 0.9 * Math.sin(tt * 2.7 + 0.3) - 0.6;
    for (let i = 0; i < w; i++) {
      const x = (i + 0.5) / R;
      let a = 0, col = [18, 16, 16];
      const dx = Math.abs(x - cx) - hw + 0.45 * tepi1(x, y) + 0.2 * tepi2(x, y);
      if (t > -0.01 && t < 1.01 && dx < 0) {
        a = 1;
        const s = serat(x, y) * 0.75 + serat2(x, y) * 0.25 + 0.08 * getar(x, y);
        const ujung = Math.min(tt, 1 - tt), dekatTepi = klem(1 + dx / 1.6);
        // ambang celah: tinggi (jarang) di tengah goresan, rendah di ujung dan dekat tepi
        const ambang = 0.62 - 0.5 * klem(1 - ujung / 0.2) - 0.22 * dekatTepi;
        if (s > ambang) a = klem(1 - (s - ambang) * 7);
        else if (s > ambang - 0.18) col = mix(col, [62, 58, 56], (s - ambang + 0.18) / 0.18 * 0.6);
        // kilap tinta basah: garis samar di kiri tengah
        const kx = cx - hw * 0.42 + 0.3 * getar(0, y);
        if (tt > 0.18 && tt < 0.6 && Math.abs(x - kx) < 0.55 * Math.sin(Math.PI * (tt - 0.18) / 0.42)) col = mix(col, [120, 116, 112], 0.55);
      } else for (const [sx, sy, sr] of ciprat) if (Math.hypot(x - sx, y - sy) < sr) { a = 1; break; }
      if (!a) continue;
      const g = 1 + (butir() - 0.5) * 0.12, o = (j * w + i) * 4;
      px[o] = Math.min(255, col[0] * g); px[o + 1] = Math.min(255, col[1] * g); px[o + 2] = Math.min(255, col[2] * g); px[o + 3] = Math.round(a * 255);
    }
  }
  return sharp(px, { raw: { width: w, height: h, channels: 4 } }).resize(W * OUT, H * OUT, { kernel: 'lanczos3' }).png().toBuffer();
}

function frame(f, v) {
  if (v === 0) return kuasTinta(f);
  const C = VARIAN[v];
  const tepi1 = noise(100 + f, 6), tepi2 = noise(200 + f, 2.2), tebal = noise(300 + f, 9), arsirN = noise(400 + f, 3);
  const kilauN = noise(500 + f, 5);
  const r = rng(600 + f);
  // cipratan tinta kecil di luar garis (posisi berubah tiap frame)
  const ciprat = Array.from({ length: 7 }, () => {
    const y = ATAS + 4 + r() * (BAWAH - ATAS - 8), sisi = r() < 0.5 ? -1 : 1;
    return [tengah(y) + sisi * (lebar(y) + 1.6 + r() * 1.8), y, 0.35 + r() * 0.55];
  });
  const px = Buffer.alloc(w * h * 4);
  for (let j = 0; j < h; j++) {
    const y = (j + 0.5) / R;
    const cx = tengah(y), rw = lebar(y);
    const yy = Math.min(Math.max(y, ATAS + rw), BAWAH - rw);
    for (let i = 0; i < w; i++) {
      const x = (i + 0.5) / R;
      const d = Math.hypot(x - cx, y - yy) - rw + 0.55 * tepi1(x, y) + 0.22 * tepi2(x, y);
      const tIn = 2.1 + 0.8 * tebal(x, y), tOut = 0.8 + 0.45 * tebal(y, x);
      let col = null;
      if (d > tOut) {
        for (const [sx, sy, sr] of ciprat) if (Math.hypot(x - sx, y - sy) < sr) { col = C.tinta; break; }
        if (!col) continue;
      } else if (d > -tIn) col = C.tinta;
      else {
        const u = klem((x - (cx - rw)) / (2 * rw));
        col = C.isi;
        // sapuan kuas kering memanjang
        const s = kuas(x, y) * 0.7 + kuas2(x, y) * 0.3;
        if (s > 0.28) col = mix(col, C.gelap, klem((s - 0.28) * 2.2) * 0.6);
        // sisi terang kiri
        if (u < 0.34) col = mix(col, C.terang, ((0.34 - u) / 0.34) * 0.55);
        // arsiran diagonal di sisi bayangan kanan (bergetar per frame)
        if (u > 0.6) {
          const fase = (x * 0.75 + y * 0.66) / 2.0 + arsirN(x, y) * 0.18;
          const fr = fase - Math.floor(fase);
          if (fr < 0.34) col = mix(col, C.arsir, klem((u - 0.6) / 0.3) * 0.5);
        }
        // bayangan bawah tutup kapsul
        if (y > BAWAH - rw - 2) col = mix(col, C.gelap, klem((y - (BAWAH - rw - 2)) / (rw + 2)) * 0.45);
        // kilau: goresan krem memanjang di kiri atas + titik di bawahnya
        const kx = cx - rw * 0.48 + 0.45 * kilauN(0, y), k0 = ATAS + rw * 0.75, k1 = ATAS + rw + 22;
        if (y > k0 && y < k1) {
          const t = (y - k0) / (k1 - k0), lw = 0.95 * Math.sin(Math.PI * Math.min(1, t * 1.15));
          if (Math.abs(x - kx) < lw) col = C.kilau;
        }
        if (Math.hypot(x - (cx - rw * 0.46), y - (ATAS + rw + 27)) < 0.95) col = C.kilau;
      }
      // butiran kertas/cetak
      const g = 1 + (butir() - 0.5) * 0.09;
      const o = (j * w + i) * 4;
      px[o] = Math.min(255, col[0] * g); px[o + 1] = Math.min(255, col[1] * g); px[o + 2] = Math.min(255, col[2] * g); px[o + 3] = 255;
    }
  }
  return sharp(px, { raw: { width: w, height: h, channels: 4 } }).resize(W * OUT, H * OUT, { kernel: 'lanczos3' }).png().toBuffer();
}

const ubin = [];
for (let v = 0; v < VARIAN.length; v++) for (let f = 0; f < FRAME; f++) ubin.push({ input: await frame(f, v), left: f * W * OUT, top: v * H * OUT });
const lembar = sharp({ create: { width: FRAME * W * OUT, height: VARIAN.length * H * OUT, channels: 4, background: { r: 0, g: 0, b: 0, alpha: 0 } } }).composite(ubin);
const keluar = fileURLToPath(new URL('../public/komik/jempol-tinta-v1.webp', import.meta.url));
await lembar.clone().webp({ quality: 88, alphaQuality: 90, effort: 6 }).toFile(keluar);
const iPr = process.argv.indexOf('--pratinjau');
if (iPr > 0) {
  // pratinjau: tiap varian di atas latar yang sesuai, diperbesar 2x
  const latar = [[239, 237, 232], [31, 31, 31], [178, 20, 30]];
  const baris = [0, 1, 0];
  const kolom = await Promise.all(latar.map(async (b, v) => sharp({ create: { width: FRAME * W * OUT + 40, height: H * OUT + 40, channels: 3, background: { r: b[0], g: b[1], b: b[2] } } })
    .composite(ubin.filter((u) => u.top === baris[v] * H * OUT).map((u) => ({ input: u.input, left: u.left + 20, top: 20 }))).png().toBuffer()));
  const lb = FRAME * W * OUT + 40;
  await sharp({ create: { width: lb * 3, height: H * OUT + 40, channels: 3, background: '#fff' } })
    .composite(kolom.map((input, v) => ({ input, left: v * lb, top: 0 }))).resize({ width: lb * 3 * 2, kernel: 'nearest' }).png().toFile(process.argv[iPr + 1]);
}
console.log('ok', keluar);
