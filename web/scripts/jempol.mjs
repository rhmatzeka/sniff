// Membuat aset penanda gulir tinta: public/komik/jempol-tinta-v2.webp
// Lembar sprite 8 frame (kolom, satu putaran mulus) x 2 warna (baris), bentuk SAMA di semua latar seperti santionispirits:
//   0 = goresan kuas tinta hitam (latar terang/kertas dan merah)
//   1 = goresan kuas merah (latar gelap)
// Gerak hidup walau tidak digulir: gelombang merambat di sepanjang goresan (lengkung berpindah dari bawah ke atas),
// lebar berdenyut, tepi "mendidih" (garis bergetar seperti animasi gambar tangan), serat kuas kering mengalir,
// cipratan tinta melayang dan berdenyut. Digambar per piksel di 8x lalu diperkecil ke 3x (anti-alias).
// Pakai: node scripts/jempol.mjs [--pratinjau out.png]   (juga menulis out.gif untuk melihat geraknya)
import sharp from 'sharp';
import { fileURLToPath } from 'node:url';

const W = 28, H = 124, R = 8, OUT = 3, FRAME = 8;
const w = W * R, h = H * R;
const TAU = Math.PI * 2;

const rng = (seed) => { let s = seed >>> 0 || 1; return () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; }; };
// value noise 2D, sel x dan y terpisah (sel y besar = serat memanjang seperti sapuan kuas)
function noise(seed, cx, cy = cx) {
  const r = rng(seed), gw = Math.ceil(W / cx) + 6, gh = Math.ceil((H + 40) / cy) + 6;
  const g = Float32Array.from({ length: gw * gh }, () => r() * 2 - 1);
  return (x, y) => {
    const fx = x / cx + 2, fy = (y + 20) / cy + 2, ix = Math.floor(fx), iy = Math.floor(fy);
    const tx = fx - ix, ty = fy - iy, sx = tx * tx * (3 - 2 * tx), sy = ty * ty * (3 - 2 * ty);
    const a = g[iy * gw + ix], b = g[iy * gw + ix + 1], c = g[(iy + 1) * gw + ix], d = g[(iy + 1) * gw + ix + 1];
    return a + (b - a) * sx + (c - a) * sy + (a - b - c + d) * sx * sy;
  };
}
const mix = (a, b, t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
const klem = (v) => Math.min(1, Math.max(0, v));

const WARNA = [
  { tinta: [18, 16, 16], serat: [64, 60, 58], kilap: [128, 124, 120] },
  { tinta: [200, 26, 34], serat: [138, 12, 20], kilap: [246, 132, 120] },
];
const serat = noise(21, 0.55, 16), serat2 = noise(22, 1.3, 40), butir = rng(99);
// cipratan tetap (posisi dasar), tiap frame melayang dan berdenyut mengikuti fase
const rc = rng(31);
const CIPRAT = Array.from({ length: 7 }, () => ({ t: 0.08 + rc() * 0.84, sisi: rc() < 0.5 ? -1 : 1, jarak: 5.4 + rc() * 2.6, r: 0.35 + rc() * 0.5, k: rc() * TAU }));

function goresan(f, v) {
  const C = WARNA[v];
  const fase = (f / FRAME) * TAU;
  // tepi mendidih: noise baru tiap frame (sengaja seperti line boil), amplitudo cukup terlihat
  const tepi1 = noise(700 + f, 5), tepi2 = noise(800 + f, 1.8), getar = noise(900 + f, 4);
  const A = 7, B = 117;
  // ujung atas/bawah ikut bergerak sedikit
  const a0 = A + 1.2 * Math.sin(fase), b0 = B + 1.2 * Math.sin(fase + 2.1);
  const ciprat = CIPRAT.map((c) => {
    const y = A + c.t * (B - A) + 3 * Math.sin(fase + c.k);
    return [W / 2 + c.sisi * (c.jarak + 0.8 * Math.sin(fase * 2 + c.k)), y, c.r * (0.55 + 0.45 * Math.sin(fase + c.k))];
  });
  const alir = 2.2 * Math.sin(fase); // serat kuas mengalir naik-turun
  const px = Buffer.alloc(w * h * 4);
  for (let j = 0; j < h; j++) {
    const y = (j + 0.5) / R, t = (y - a0) / (b0 - a0), tt = klem(t);
    // gelombang merambat (lengkung berpindah sepanjang goresan) + lengkung dasar
    const gel = 1.7 * Math.sin(TAU * tt * 1.1 - fase) * Math.sin(Math.PI * tt);
    const cx = W / 2 - 0.6 + 0.9 * Math.sin(tt * 2.7 + 0.3) + gel;
    const hw = 4.7 * Math.pow(Math.sin(Math.PI * tt), 0.4) * (1 + 0.13 * Math.sin(TAU * tt * 1.7 + fase)) * (1 + 0.05 * Math.sin(fase * 2));
    for (let i = 0; i < w; i++) {
      const x = (i + 0.5) / R;
      let a = 0, col = C.tinta;
      const dx = Math.abs(x - cx) - hw + 0.6 * tepi1(x, y) + 0.28 * tepi2(x, y);
      if (t > -0.01 && t < 1.01 && dx < 0) {
        a = 1;
        const s = serat(x - gel * 0.6, y + alir) * 0.75 + serat2(x, y + alir) * 0.25 + 0.1 * getar(x, y);
        const ujung = Math.min(tt, 1 - tt), dekatTepi = klem(1 + dx / 1.6);
        // celah kuas kering: jarang di tengah, banyak di ujung dan dekat tepi
        const ambang = 0.62 - 0.5 * klem(1 - ujung / 0.2) - 0.22 * dekatTepi;
        if (s > ambang) a = klem(1 - (s - ambang) * 7);
        else if (s > ambang - 0.18) col = mix(col, C.serat, ((s - ambang + 0.18) / 0.18) * 0.6);
        // kilap tinta basah di kiri, ikut gelombang dan bergeser naik-turun
        const k0 = 0.16 + 0.05 * Math.sin(fase), k1 = k0 + 0.42;
        const kx = cx - hw * 0.42 + 0.3 * getar(0, y);
        if (tt > k0 && tt < k1 && Math.abs(x - kx) < 0.6 * Math.sin((Math.PI * (tt - k0)) / (k1 - k0))) col = mix(col, C.kilap, 0.6);
      } else for (const [sx, sy, sr] of ciprat) if (Math.hypot(x - sx, y - sy) < sr) { a = 1; break; }
      if (!a) continue;
      const g = 1 + (butir() - 0.5) * 0.12, o = (j * w + i) * 4;
      px[o] = Math.min(255, col[0] * g); px[o + 1] = Math.min(255, col[1] * g); px[o + 2] = Math.min(255, col[2] * g); px[o + 3] = Math.round(a * 255);
    }
  }
  return sharp(px, { raw: { width: w, height: h, channels: 4 } }).resize(W * OUT, H * OUT, { kernel: 'lanczos3' }).png().toBuffer();
}

const ubin = [];
for (let v = 0; v < WARNA.length; v++) for (let f = 0; f < FRAME; f++) ubin.push({ input: await goresan(f, v), left: f * W * OUT, top: v * H * OUT });
const lembar = sharp({ create: { width: FRAME * W * OUT, height: WARNA.length * H * OUT, channels: 4, background: { r: 0, g: 0, b: 0, alpha: 0 } } }).composite(ubin);
const keluar = fileURLToPath(new URL('../public/komik/jempol-tinta-v2.webp', import.meta.url));
await lembar.clone().webp({ quality: 88, alphaQuality: 90, effort: 6 }).toFile(keluar);
const iPr = process.argv.indexOf('--pratinjau');
if (iPr > 0) {
  // pratinjau: varian di atas latar yang sesuai (kertas, gelap, merah)
  const latar = [[239, 237, 232], [31, 31, 31], [178, 20, 30]], baris = [0, 1, 0];
  const lb = FRAME * W * OUT + 40, tb = H * OUT + 40;
  const kolom = await Promise.all(latar.map((b, v) => sharp({ create: { width: lb, height: tb, channels: 3, background: { r: b[0], g: b[1], b: b[2] } } })
    .composite(ubin.filter((u) => u.top === baris[v] * H * OUT).map((u) => ({ input: u.input, left: u.left + 20, top: 20 }))).png().toBuffer()));
  await sharp({ create: { width: lb, height: tb * 3, channels: 3, background: '#fff' } })
    .composite(kolom.map((input, v) => ({ input, left: 0, top: v * tb }))).png().toFile(process.argv[iPr + 1]);
  // GIF animasi untuk melihat geraknya: hitam di kertas + merah di gelap berdampingan
  const gelap = await sharp({ create: { width: 120, height: tb, channels: 3, background: '#1f1f1f' } }).png().toBuffer();
  const gifF = [];
  for (let f = 0; f < FRAME; f++) {
    gifF.push(await sharp({ create: { width: 240, height: tb, channels: 3, background: '#efede8' } })
      .composite([{ input: gelap, left: 120, top: 0 }, { input: ubin[f].input, left: 18, top: 20 }, { input: ubin[FRAME + f].input, left: 138, top: 20 }]).raw().toBuffer());
  }
  await sharp(Buffer.concat(gifF), { raw: { width: 240, height: tb * FRAME, channels: 3, pageHeight: tb } })
    .gif({ delay: Array(FRAME).fill(83), loop: 0 }).toFile(process.argv[iPr + 1].replace(/\.png$/, '.gif'));
}
console.log('ok', keluar);
