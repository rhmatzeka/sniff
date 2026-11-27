// Elemen tinta prosedural gaya komik flat (dirender saat build, deterministik):
// langit sapuan kuas kering, awan putih polos + cipratan, garis angin, garis tanah perspektif, garis kecepatan.

let S = 7;
const acak = (): number => { S = (S * 1664525 + 1013904223) >>> 0; return S / 4294967296; };
const f = (n: number): string => n.toFixed(1);

/** Sapuan kuas kering mendatar untuk langit arang (viewBox w x h). */
export function sapuan(w = 1600, h = 900, n = 60, benih = 11): string {
  S = benih;
  let out = '';
  for (let i = 0; i < n; i++) {
    const y = acak() * h, x0 = -200 + acak() * w * 0.7, pj = 300 + acak() * 1100;
    const tebal = 3 + Math.pow(acak(), 2) * 34, gel = (acak() - 0.5) * 40;
    const gelap = acak() < 0.55;
    const warna = gelap ? '#161616' : '#3b3b3b', op = (0.35 + acak() * 0.5).toFixed(2);
    const putus = `${f(pj * (0.3 + acak() * 0.5))} ${f(8 + acak() * 60)} ${f(pj * 0.3)} ${f(20 + acak() * 90)}`;
    out += `<path d="M${f(x0)} ${f(y)} C${f(x0 + pj * 0.3)} ${f(y + gel)} ${f(x0 + pj * 0.7)} ${f(y - gel)} ${f(x0 + pj)} ${f(y + gel * 0.4)}" stroke="${warna}" stroke-opacity="${op}" stroke-width="${f(tebal)}" stroke-linecap="round" stroke-dasharray="${putus}" fill="none"/>`;
  }
  return out;
}

/** Tepi awan: punggung lingkaran yang meninggi di tengah, dasar rata, cipratan bintik di atasnya. */
export function awan(w = 1600, h = 700, benih = 5, dasar = 0.62): { badan: string; bintik: string } {
  S = benih;
  const bump = (x: number, cy: number, r: number): string => `M${f(x - r)} ${f(cy)}a${f(r)} ${f(r)} 0 1 0 ${f(2 * r)} 0a${f(r)} ${f(r)} 0 1 0 ${f(-2 * r)} 0Z`;
  const tinggi = (x: number): number => Math.exp(-Math.pow((x - w * 0.52) / (w * 0.22), 2));
  let badan = `M0 ${h}V${f(h * dasar)}H${w}V${h}Z`;
  // baris dasar: tonjolan kecil-sedang yang rapat
  for (let x = -60; x < w + 60; x += 22 + acak() * 34) {
    const t = tinggi(x), r = 22 + t * 40 + acak() * 34;
    badan += bump(x, h * dasar - t * h * 0.16 + (acak() - 0.5) * 24, r);
  }
  // menara tengah: tumpukan tonjolan yang makin kecil ke atas, tepi bergerigi seperti kumulus tinta
  for (let lapis = 1; lapis <= 4; lapis++) {
    for (let x = w * 0.2; x < w * 0.84; x += 26 + acak() * 40) {
      const t = tinggi(x);
      if (t < 0.25 + lapis * 0.12) continue;
      const r = 18 + t * (60 - lapis * 9) + acak() * 26;
      badan += bump(x + (acak() - 0.5) * 30, h * dasar - t * h * (0.16 + lapis * 0.1) + (acak() - 0.5) * 30, r);
    }
  }
  let bintik = '';
  for (let i = 0; i < 38; i++) {
    const x = w * (0.22 + acak() * 0.6), t = tinggi(x);
    const y = h * dasar - t * h * 0.56 - 30 - acak() * 170, r = 3 + Math.pow(acak(), 2) * 20;
    bintik += `M${f(x - r)} ${f(y)}a${f(r)} ${f(r * 0.9)} 0 1 0 ${f(2 * r)} 0a${f(r)} ${f(r * 0.9)} 0 1 0 ${f(-2 * r)} 0Z`;
  }
  return { badan, bintik };
}

/** Garis angin tipis melengkung melintasi kabut. */
export function angin(w = 1600, h = 900, n = 18, benih = 9): string {
  S = benih;
  let out = '';
  for (let i = 0; i < n; i++) {
    const y = h * (0.3 + acak() * 0.5), x = acak() * w * 0.9, pj = 120 + acak() * 380, l = (acak() - 0.5) * 50;
    out += `<path d="M${f(x)} ${f(y)} q${f(pj / 2)} ${f(l)} ${f(pj)} ${f(l * 0.2)}" stroke="#161616" stroke-width="${f(1.2 + acak() * 2)}" fill="none" stroke-linecap="round"/>`;
  }
  return out;
}

/** Garis tanah perspektif putus-putus dari titik hilang ke bawah. */
export function tanah(w = 1600, h = 900, n = 22, benih = 3): string {
  S = benih;
  const vx = w * 0.5, vy = h * 0.42;
  let out = '';
  for (let i = 0; i < n; i++) {
    const tx = -w * 0.4 + (i / (n - 1)) * w * 1.8 + (acak() - 0.5) * 60;
    const a = 0.5 + acak() * 0.3, b = Math.min(1, a + 0.15 + acak() * 0.3);
    out += `<path d="M${f(vx + (tx - vx) * a)} ${f(vy + (h - vy) * a)}L${f(vx + (tx - vx) * b)} ${f(vy + (h - vy) * b)}" stroke="#161616" stroke-width="${f(1.4 + acak() * 1.6)}" stroke-dasharray="${f(20 + acak() * 60)} ${f(10 + acak() * 40)}" fill="none"/>`;
  }
  return out;
}

/** Garis kecepatan pendek memancar dari pusat (untuk panel potret). */
export function kecepatan(w = 1000, h = 1000, n = 26, benih = 13): string {
  S = benih;
  const cx = w / 2, cy = h / 2;
  let out = '';
  for (let i = 0; i < n; i++) {
    const a = (i / n) * Math.PI * 2 + (acak() - 0.5) * 0.2, r0 = 0.42 + acak() * 0.06, r1 = r0 + 0.04 + acak() * 0.08;
    out += `<path d="M${f(cx + Math.cos(a) * w * r0)} ${f(cy + Math.sin(a) * h * r0)}L${f(cx + Math.cos(a) * w * r1)} ${f(cy + Math.sin(a) * h * r1)}" stroke="#161616" stroke-width="${f(1.5 + acak() * 2)}" stroke-dasharray="${acak() < 0.4 ? '14 8' : 'none'}"/>`;
  }
  return out;
}

/** Bayangan arsir di bawah kaki: elips goresan mendatar, rapat di tengah, sedikit memanjang ke belakang. */
export function bayangan(w = 400, h = 60, benih = 17): string {
  S = benih;
  const cx = w * 0.47, cy = h * 0.5;
  let out = '';
  for (let i = 0; i < 46; i++) {
    const t = (i + 0.5) / 46, y = h * (0.08 + t * 0.84);
    const e = Math.sqrt(Math.max(0, 1 - Math.pow((y - cy) / (h * 0.46), 2)));
    const kiri = cx - w * 0.5 * e * (0.8 + acak() * 0.2), kanan = cx + w * 0.34 * e * (0.7 + acak() * 0.3);
    if (kanan - kiri < 6) continue;
    const tb = (0.9 + e * 1.6) * (0.85 + acak() * 0.3), op = (0.45 + e * 0.5).toFixed(2);
    out += `<path d="M${f(kiri)} ${f(y)}H${f(kanan)}" stroke="#161616" stroke-opacity="${op}" stroke-width="${f(tb)}" stroke-linecap="round"/>`;
  }
  return out;
}

/** Lantai berjalan: goresan putus-putus mendatar, makin tebal/panjang ke bawah (perspektif).
 *  Pola berulang tiap w px dan digambar dua kali (viewBox 2w) supaya bisa digeser -50% tanpa sambungan. */
export function lantai(w = 1600, h = 400, baris = 9, benih = 21, dari = 0, sampai = 1): string {
  S = benih;
  let out = '';
  for (let r = 0; r < baris; r++) {
    const t = dari + (sampai - dari) * (r / Math.max(1, baris - 1));
    const y = h * Math.pow(t, 1.5), k = 0.25 + t;
    const n = 4 + Math.floor(acak() * 4);
    for (let i = 0; i < n; i++) {
      const x = acak() * w, pj = (30 + acak() * 140) * k, tb = (1 + acak() * 1.6) * k * 1.4;
      for (const g of [0, w]) out += `<path d="M${f(x + g)} ${f(y)}h${f(pj)}" stroke="#161616" stroke-width="${f(tb)}" stroke-linecap="round"/>`;
    }
  }
  return out;
}

/** Garis angin berulang (viewBox 2w x h) untuk dialirkan terus ke kiri. */
export function anginJalan(w = 1600, h = 600, n = 14, benih = 31): string {
  S = benih;
  let out = '';
  for (let i = 0; i < n; i++) {
    const y = acak() * h, x = acak() * w, pj = 140 + acak() * 360, l = (acak() - 0.5) * 36;
    const tb = 1.1 + acak() * 1.8;
    for (const g of [0, w]) out += `<path d="M${f(x + g)} ${f(y)}q${f(pj / 2)} ${f(l)} ${f(pj)} ${f(l * 0.3)}" stroke="#161616" stroke-width="${f(tb)}" fill="none" stroke-linecap="round"/>`;
  }
  return out;
}

/**
 * Hembusan angin yang mengalir: tiap garis lengkung panjang hanya terlihat sepotong (dasharray),
 * potongan itu meluncur sepanjang garis dari kanan ke kiri lewat animasi stroke-dashoffset (CSS .tiup).
 * Durasi + jeda tiap garis berbeda (style inline) supaya tidak serempak.
 */
export function tiupan(w = 1600, h = 900, n = 16, benih = 41, y0 = 0, y1 = 1, warna = '#161616', tebal: [number, number] = [1, 2.6]): string {
  S = benih;
  let out = '';
  for (let i = 0; i < n; i++) {
    const y = h * (y0 + acak() * (y1 - y0)), x = w * (0.35 + acak() * 0.75), pj = w * (0.45 + acak() * 0.4);
    const l = (acak() - 0.5) * h * 0.08, ikal = acak() < 0.3;
    const tb = tebal[0] + acak() * (tebal[1] - tebal[0]);
    // dari kanan ke kiri, sedikit naik-turun; sebagian berakhir dengan ikal kecil seperti angin komik
    let d = `M${f(x)} ${f(y)}c${f(-pj * 0.3)} ${f(l)} ${f(-pj * 0.6)} ${f(-l)} ${f(-pj)} ${f(l * 0.4)}`;
    if (ikal) { const r = 14 + acak() * 22; d += `a${f(r)} ${f(r)} 0 1 1 ${f(r * 0.4)} ${f(-r * 1.6)}`; }
    const t = 2.6 + acak() * 3.2, dl = -acak() * t;
    out += `<path class="tiup" d="${d}" pathLength="100" stroke="${warna}" stroke-width="${f(tb)}" style="animation-duration:${f(t)}s;animation-delay:${f(dl)}s"/>`;
  }
  return out;
}

/** Butir debu/pasir yang terbang ke kiri sambil bergelombang (CSS .butir, --dy = naik-turun). */
export function debu(w = 1600, h = 900, n = 40, benih = 53, y0 = 0.45, y1 = 1, warna = '#2a2622'): string {
  S = benih;
  let out = '';
  for (let i = 0; i < n; i++) {
    const x = w * (0.2 + acak() * 0.9), y = h * (y0 + acak() * (y1 - y0)), r = 0.8 + Math.pow(acak(), 2) * 3.2;
    const t = 3 + acak() * 4, dl = -acak() * t, dy = (acak() - 0.5) * 80;
    out += `<circle class="butir" cx="${f(x)}" cy="${f(y)}" r="${f(r)}" fill="${warna}" style="--dy:${f(dy)}px;animation-duration:${f(t)}s;animation-delay:${f(dl)}s"/>`;
  }
  return out;
}

/**
 * Awan bergolak gaya referensi: lingkaran yang dilebur filter "goo" (blur + ambang alfa) jadi satu bentuk cair
 * bertepi organik. Geometri = bentuk AKHIR (dasar rata di `dasar`*h, gundukan tengah), dibagi dua grup supaya
 * bisa digeser terpisah saat gulir: `pita` (dasar selebar layar) dan `gunung` (gundukan + cipratan naik).
 * Tiap lingkaran berdenyut (.dd, durasi/jeda acak lewat style) dan cipratan (.cp) lepas dari puncak lalu naik
 * mengecil (--dx/--dy). Satuan viewBox w x h.
 */
export interface AwanData {
  /** per lingkaran: grup (0 pita, 1 gunung), jenis (0 berdenyut, 1 cipratan), x, y, r, durasi, jeda, dx, dy */
  c: number[];
  /** garis atas kotak pita dan kotak gunung (x0, x1, y) dalam satuan viewBox */
  yPita: number;
  gunung: [number, number, number];
}
export function awanDidih(w = 1600, h = 700, benih = 5, dasar = 0.62): { pita: string; gunung: string; atasGunung: number; data: AwanData } {
  S = benih;
  const c: number[] = [];
  const r1 = (n: number): number => Math.round(n * 10) / 10;
  const bulat = (g: number, x: number, y: number, r: number, jenis: number, dur: number, jeda: number, dx = 0, dy = 0): string => {
    c.push(g, jenis, r1(x), r1(y), r1(r), r1(dur * 100) / 100, r1(jeda * 100) / 100, r1(dx), r1(dy));
    return jenis
      ? `<circle class="cp" cx="${f(x)}" cy="${f(y)}" r="${f(r)}" style="--dx:${f(dx)}px;--dy:${f(dy)}px;animation-duration:${f(dur)}s;animation-delay:${f(jeda)}s"/>`
      : `<circle class="dd" cx="${f(x)}" cy="${f(y)}" r="${f(r)}" style="animation-duration:${f(dur)}s;animation-delay:${f(jeda)}s"/>`;
  };
  const denyut = (): [number, number] => [1.8 + acak() * 2.6, -acak() * 4];
  const yDasar = h * dasar;
  // pita: kotak dasar (memanjang jauh ke bawah) + deretan tonjolan di tepi atasnya
  let pita = `<rect x="-60" y="${f(yDasar)}" width="${w + 120}" height="${f(h - yDasar + 170)}"/>`;
  for (let x = -80; x < w + 80; x += 26 + acak() * 38) {
    const r = 20 + acak() * 34, y = yDasar + 6 + (acak() - 0.5) * 18;
    pita += bulat(0, x, y, r, 0, ...denyut());
  }
  // cipratan kecil dari tepi atas pita (layar judul sudah bergolak sebelum gundukan naik)
  for (let i = 0; i < 16; i++) {
    const x = w * (0.08 + acak() * 0.84), r = 6 + acak() * 13, durasi = 2 + acak() * 2.2;
    const dx = (acak() - 0.5) * 50, dy = -30 - acak() * 50;
    pita += bulat(0, x, yDasar - 4, r, 1, durasi, -acak() * durasi, dx, dy);
  }
  const tinggi = (x: number): number => Math.exp(-Math.pow((x - w * 0.52) / (w * 0.21), 2));
  // gunung: kaki lebar menyatu ke pita, makin ke atas makin sempit (tumpukan lingkaran seperti kumulus)
  let gunung = `<rect x="${f(w * 0.16)}" y="${f(yDasar - 10)}" width="${f(w * 0.72)}" height="${f(h - yDasar + 20)}"/>`;
  let atas = yDasar;
  for (let lapis = 0; lapis <= 6; lapis++) {
    for (let x = w * 0.12; x < w * 0.92; x += 30 + acak() * 40) {
      const t = tinggi(x);
      if (t < 0.12 + lapis * 0.13) continue;
      const r = 26 + t * (72 - lapis * 7) + acak() * 22;
      const y = yDasar - t * h * (0.08 + lapis * 0.075) + (acak() - 0.5) * 26;
      atas = Math.min(atas, y - r);
      const xx = x + (acak() - 0.5) * 34;
      gunung += bulat(1, xx, y, r, 0, ...denyut());
    }
  }
  // gumpalan kecil di sepanjang permukaan gundukan: tepi bergerigi seperti kembang kol (referensi)
  for (let i = 0; i < 70; i++) {
    const x = w * (0.14 + acak() * 0.76), t = tinggi(x);
    if (t < 0.12) continue;
    const yy = yDasar - t * h * 0.53 - 4 + acak() * 46, r = 12 + acak() * 22;
    gunung += bulat(1, x, yy, r, 0, ...denyut());
  }
  // cipratan: gumpalan kecil yang lepas dari puncak dan naik 60-200 satuan sambil mengecil (berulang, jeda acak)
  for (let i = 0; i < 30; i++) {
    const x = w * (0.3 + acak() * 0.44), t = tinggi(x);
    const y = yDasar - t * h * 0.53 + 14 + acak() * 24, r = 8 + acak() * 20;
    const durasi = 2.2 + acak() * 2.4;
    const dx = (acak() - 0.5) * 80, dy = -60 - acak() * 140;
    gunung += bulat(1, x, y, r, 1, durasi, -acak() * durasi, dx, dy);
  }
  return { pita, gunung, atasGunung: atas, data: { c, yPita: yDasar, gunung: [w * 0.16, w * 0.88, yDasar - 10] } };
}

/** Data angin untuk kanvas (lihat scripts/angin-kanvas.ts): garis tiup sebagai polyline + butir debu. */
export interface AnginData {
  /** per garis: [warna, tebal, durasi, jeda, ...titik x,y] */
  garis: (string | number)[][];
  /** per butir: x, y, r, durasi, jeda, dy (warna per kelompok di `warnaButir`) */
  butir: number[][];
  warnaButir: string[];
}
export function anginData(w: number, h: number, kelompok: { garis?: [number, number, number, number, string, [number, number]]; butir?: [number, number, number, number, string] }[]): AnginData {
  const out: AnginData = { garis: [], butir: [], warnaButir: [] };
  for (const k of kelompok) {
    if (k.garis) {
      const [n, benih, y0, y1, warna, tebal] = k.garis;
      S = benih;
      for (let i = 0; i < n; i++) {
        const y = h * (y0 + acak() * (y1 - y0)), x = w * (0.35 + acak() * 0.75), pj = w * (0.45 + acak() * 0.4);
        const l = (acak() - 0.5) * h * 0.08, ikal = acak() < 0.3;
        const tb = tebal[0] + acak() * (tebal[1] - tebal[0]);
        let r = 0;
        if (ikal) r = 14 + acak() * 22;
        const t = 2.6 + acak() * 3.2, dl = -acak() * t;
        // kurva kubik dari (x,y) ke kiri, dicuplik jadi polyline
        const p: number[] = [];
        const c1x = x - pj * 0.3, c1y = y + l, c2x = x - pj * 0.6, c2y = y - l, ex = x - pj, ey = y + l * 0.4;
        for (let s = 0; s <= 24; s++) {
          const u = s / 24, v = 1 - u;
          p.push(v * v * v * x + 3 * v * v * u * c1x + 3 * v * u * u * c2x + u * u * u * ex, v * v * v * y + 3 * v * v * u * c1y + 3 * v * u * u * c2y + u * u * u * ey);
        }
        if (ikal) {
          // ikal kecil di ujung: busur hampir satu putaran
          const cx = ex + r * 0.2, cy = ey - r * 0.8;
          const a0 = Math.atan2(ey - cy, ex - cx);
          for (let s = 1; s <= 10; s++) { const a = a0 + (s / 10) * Math.PI * 1.7; p.push(cx + Math.cos(a) * r * 0.85, cy + Math.sin(a) * r * 0.85); }
        }
        out.garis.push([warna, tb, t, dl, ...p.map((v) => Math.round(v))]);
      }
    }
    if (k.butir) {
      const [n, benih, y0, y1, warna] = k.butir;
      S = benih;
      let wi = out.warnaButir.indexOf(warna);
      if (wi < 0) { wi = out.warnaButir.length; out.warnaButir.push(warna); }
      for (let i = 0; i < n; i++) {
        const x = w * (0.2 + acak() * 0.9), y = h * (y0 + acak() * (y1 - y0)), r = 0.8 + Math.pow(acak(), 2) * 3.2;
        const t = 3 + acak() * 4, dl = -acak() * t, dy = (acak() - 0.5) * 80;
        out.butir.push([Math.round(x), Math.round(y), Math.round(r * 10) / 10, Math.round(t * 100) / 100, Math.round(dl * 100) / 100, Math.round(dy), wi]);
      }
    }
  }
  return out;
}



/**
 * Awan kumulus dari gumpalan lingkaran saja (tanpa kotak dasar): ujung kiri-kanan membulat, dasar lingkaran turun
 * melewati viewBox sehingga tertutup lantai di cakrawala. viewBox w x h, puncak tertinggi di sekitar `puncak`.
 */
export function awanGumpal(w = 1000, h = 500, benih = 7, puncak = 0.5): string {
  S = benih;
  const bulat = (x: number, y: number, r: number): string => `M${f(x - r)} ${f(y)}a${f(r)} ${f(r)} 0 1 0 ${f(2 * r)} 0a${f(r)} ${f(r)} 0 1 0 ${f(-2 * r)} 0Z`;
  const tinggi = (x: number): number => Math.exp(-Math.pow((x - w * puncak) / (w * 0.26), 2));
  let d = '';
  // baris dasar: lingkaran besar yang dasarnya melewati bawah viewBox
  for (let x = w * 0.08; x < w * 0.92; x += w * (0.06 + acak() * 0.05)) {
    const t = tinggi(x), r = h * (0.16 + t * 0.14 + acak() * 0.06);
    d += bulat(x, h * 0.98 - r * 0.35, r);
  }
  // tumpukan atas makin kecil ke puncak
  for (let lapis = 1; lapis <= 3; lapis++) {
    for (let x = w * 0.18; x < w * 0.82; x += w * (0.07 + acak() * 0.05)) {
      const t = tinggi(x);
      if (t < 0.2 + lapis * 0.18) continue;
      const r = h * (0.12 + t * 0.1 - lapis * 0.015 + acak() * 0.04);
      d += bulat(x + (acak() - 0.5) * w * 0.03, h * (0.82 - t * lapis * 0.2) + (acak() - 0.5) * h * 0.04, r);
    }
  }
  return d;
}
