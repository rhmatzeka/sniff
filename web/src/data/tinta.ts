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
export function tiupan(w = 1600, h = 900, n = 16, benih = 41, y0 = 0, y1 = 1, warna = '#161616', tebal = [1, 2.6]): string {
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
export function awanDidih(w = 1600, h = 700, benih = 5, dasar = 0.62): { pita: string; gunung: string; atasGunung: number } {
  S = benih;
  const bulat = (x: number, y: number, r: number, kelas: string, gaya: string): string =>
    `<circle class="${kelas}" cx="${f(x)}" cy="${f(y)}" r="${f(r)}" style="${gaya}"/>`;
  const denyut = (): string => `animation-duration:${f(1.8 + acak() * 2.6)}s;animation-delay:${f(-acak() * 4)}s`;
  const yDasar = h * dasar;
  // pita: kotak dasar (memanjang jauh ke bawah) + deretan tonjolan di tepi atasnya
  let pita = `<rect x="-60" y="${f(yDasar)}" width="${w + 120}" height="${f(h - yDasar + 170)}"/>`;
  for (let x = -80; x < w + 80; x += 26 + acak() * 38) {
    const r = 20 + acak() * 34;
    pita += bulat(x, yDasar + 6 + (acak() - 0.5) * 18, r, 'dd', denyut());
  }
  // cipratan kecil dari tepi atas pita (layar judul sudah bergolak sebelum gundukan naik)
  for (let i = 0; i < 16; i++) {
    const x = w * (0.08 + acak() * 0.84), r = 6 + acak() * 13, durasi = 2 + acak() * 2.2;
    pita += bulat(x, yDasar - 4, r, 'cp', `--dx:${f((acak() - 0.5) * 50)}px;--dy:${f(-30 - acak() * 50)}px;animation-duration:${f(durasi)}s;animation-delay:${f(-acak() * durasi)}s`);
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
      gunung += bulat(x + (acak() - 0.5) * 34, y, r, 'dd', denyut());
    }
  }
  // cipratan: gumpalan kecil yang lepas dari puncak dan naik sambil mengecil (berulang, jeda acak)
  // titik awal di permukaan gundukan (kira-kira), lalu naik 60-200 satuan sambil mengecil dan memudar
  for (let i = 0; i < 30; i++) {
    const x = w * (0.3 + acak() * 0.44), t = tinggi(x);
    const y = yDasar - t * h * 0.53 + 14 + acak() * 24, r = 8 + acak() * 20;
    const durasi = 2.2 + acak() * 2.4;
    gunung += bulat(x, y, r, 'cp', `--dx:${f((acak() - 0.5) * 80)}px;--dy:${f(-60 - acak() * 140)}px;animation-duration:${f(durasi)}s;animation-delay:${f(-acak() * durasi)}s`);
  }
  return { pita, gunung, atasGunung: atas };
}
