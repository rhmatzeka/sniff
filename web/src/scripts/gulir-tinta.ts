export {};
import { gulirY } from './gulir-y';
// Penanda gulir tinta (pengganti scrollbar bawaan di layar ber-mouse) + logo kop yang warnanya terbalik PER PIKSEL.
// - Jempol = aset lukis (public/komik/jempol-tinta-v2.webp, dibuat scripts/jempol.mjs): goresan kuas tinta hitam di
//   latar terang/merah, goresan kuas merah di latar gelap. 8 frame bergelombang diputar CSS walau tidak digulir.
//   Bisa diseret dan jalurnya bisa diklik. Varian dipilih dari latar di bawah jempol (data-latar).
// - Logo: lapisan .logo-balik di atas huruf + lingkar luar hidung memakai backdrop-filter (abu-abu, dibalik,
//   kontras tinggi) yang dipotong topeng berbentuk huruf. Bagian huruf yang menimpa hitam jadi putih, yang menimpa
//   kertas jadi hitam, yang menimpa merah jadi putih, masing-masing per piksel (huruf "f" saja bisa berubah).
type Latar = 'terang' | 'gelap' | 'merah';
const akar = document.documentElement;
const wadah = document.querySelector<HTMLElement>('.gulir-tinta');
const logo = document.querySelector<HTMLElement>('.kop .logo');
const halus = matchMedia('(pointer: fine)').matches;
const klem = (v: number): number => Math.min(1, Math.max(0, v));

// ---------- baca latar (untuk varian jempol, dan cadangan warna logo kalau backdrop-filter tidak ada) ----------
const LEWATI = '.kop, .gulir-tinta, .pemuat, .suara, #suara, .lompat';
function kelas(warna: string): Latar | null {
  const m = warna.match(/[\d.]+/g);
  if (!m || m.length < 3) return null;
  const [r, g, b] = m.map(Number) as [number, number, number];
  const a = m.length > 3 ? Number(m[3]) : 1;
  if (a < 0.5) return null;
  if (r > 120 && r > g * 1.8 && r > b * 1.8) return 'merah';
  return 0.2126 * r + 0.7152 * g + 0.0722 * b < 110 ? 'gelap' : 'terang';
}
function latarDi(x: number, y: number): Latar {
  for (const el of document.elementsFromPoint(x, y)) {
    if (el.closest(LEWATI)) continue;
    // kanvas peralihan "tinta naik" (tinta-naik.ts): kertas di atas, hitam di bawah. Ambang medannya y ~ 0,52
    // dari tinggi bloknya, jadi latarnya dihitung dari posisi titik di dalam blok (pikselnya tidak bisa dibaca)
    if (el instanceof HTMLCanvasElement && el.classList.contains('tinta-naik') && el.parentElement) {
      const b = el.parentElement.getBoundingClientRect(), mulai = Number(el.dataset['mulai'] ?? 0);
      const yy = mulai + ((y - b.top) / Math.max(1, b.height)) * (1 - mulai);
      if (yy > 0.56) return 'gelap';
      if (el.dataset['tembus'] !== undefined) continue;
      return 'terang';
    }
    for (let e: Element | null = el; e; e = e.parentElement) {
      const d = (e as HTMLElement).dataset?.['latar'] as Latar | undefined;
      if (d) return d;
      const k = kelas(getComputedStyle(e).backgroundColor);
      if (k) return k;
    }
  }
  return kelas(getComputedStyle(document.body).backgroundColor) ?? 'terang';
}
function setLatar(el: HTMLElement | null, l: Latar): void {
  if (el && el.dataset['latar'] !== l) el.dataset['latar'] = l;
}

// ---------- logo terbalik per piksel ----------
const balik = logo?.querySelector<HTMLElement>('.logo-balik') ?? null;
const bisaBalik = !!balik && (CSS.supports('backdrop-filter', 'invert(1)') || CSS.supports('-webkit-backdrop-filter', 'invert(1)'));
async function topengLogo(): Promise<void> {
  if (!logo || !balik || !bisaBalik) return;
  await document.fonts.ready;
  // diukur dari kotak logo (lapisan .logo-balik masih display:none sebelum aktif), inset -6px seperti di CSS
  const rl = logo.getBoundingClientRect();
  if (!rl.width || !rl.height) return;
  const rb = { left: rl.left - 6, top: rl.top - 6, width: rl.width + 12, height: rl.height + 12 };
  const dpr = Math.min(3, devicePixelRatio || 1);
  const cv = document.createElement('canvas');
  cv.width = Math.ceil(rb.width * dpr); cv.height = Math.ceil(rb.height * dpr);
  const c = cv.getContext('2d');
  if (!c) return;
  c.scale(dpr, dpr);
  c.fillStyle = c.strokeStyle = '#000';
  // huruf: digambar dengan font yang sama persis di posisi span aslinya
  const teks = logo.querySelector<HTMLElement>('.logo-teks');
  if (teks && teks.offsetWidth) {
    const cs = getComputedStyle(teks), rt = teks.getBoundingClientRect();
    c.font = `${cs.fontStyle} ${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`;
    const m = c.measureText(teks.textContent ?? '');
    const asc = m.fontBoundingBoxAscent, desc = m.fontBoundingBoxDescent;
    c.fillText(teks.textContent ?? '', rt.left - rb.left, rt.top - rb.top + (rt.height - asc - desc) / 2 + asc);
  }
  // lingkar luar hidung (hanya di LUAR badan hidung, supaya badan merahnya tetap merah)
  const svg = logo.querySelector<SVGSVGElement>('svg.hidung'), badan = svg?.querySelector('path');
  if (svg && badan) {
    const rs = svg.getBoundingClientRect(), sk = rs.width / 64, p = new Path2D(badan.getAttribute('d') ?? '');
    c.save(); c.translate(rs.left - rb.left, rs.top - rb.top); c.scale(sk, sk);
    c.lineWidth = 7; c.lineJoin = 'round'; c.stroke(p);
    c.globalCompositeOperation = 'destination-out'; c.fill(p);
    c.restore();
  }
  balik.style.setProperty('--topeng', `url(${cv.toDataURL()})`);
  akar.classList.add('logo-balik-aktif');
}
if (logo && bisaBalik) {
  let antre = false;
  const ulang = (): void => { if (antre) return; antre = true; requestAnimationFrame(() => { antre = false; void topengLogo(); }); };
  new ResizeObserver(ulang).observe(logo);
  document.fonts.addEventListener?.('loadingdone', ulang);
  void topengLogo();
}

// ---------- penanda gulir ----------
if (wadah && halus) {
  const jempol = wadah.querySelector<HTMLElement>('.gt-jempol')!;
  akar.classList.add('gulir-kustom');
  const ATAS = 6, BAWAH = 6, TINGGI = 124;
  let ruang = 0, maks = 1, yJ = 0;
  const ukur = (): void => {
    const vh = innerHeight, dok = document.documentElement.scrollHeight;
    maks = Math.max(1, dok - vh);
    wadah.hidden = dok <= vh + 2;
    ruang = Math.max(0, vh - ATAS - BAWAH - TINGGI);
  };
  const posisi = (): void => {
    yJ = ATAS + klem(gulirY() / maks) * ruang;
    jempol.style.transform = `translate3d(0,${yJ.toFixed(1)}px,0)`;
  };
  const baca = (): void => {
    // tiga titik di sepanjang jempol, suara terbanyak menang (satu titik bisa kena garis tinta kecil)
    const x = innerWidth - 10, hit: Record<Latar, number> = { terang: 0, gelap: 0, merah: 0 };
    for (const f of [0.25, 0.5, 0.75]) hit[latarDi(x, Math.min(innerHeight - 2, yJ + TINGGI * f))]++;
    setLatar(wadah, (Object.keys(hit) as Latar[]).reduce((a, b) => (hit[b] > hit[a] ? b : a)));
    // cadangan untuk browser tanpa backdrop-filter: logo berganti warna utuh
    if (logo && !bisaBalik) { const r = logo.getBoundingClientRect(); setLatar(logo, latarDi(r.left + 16, r.top + r.height / 2)); }
  };
  // Posisi jempol ditulis tiap frame, tapi latar dibaca JARANG dan di luar frame: elementsFromPoint +
  // getComputedStyle di dalam rAF memaksa hitung ulang gaya + hit-test di tengah frame gulir (dulu ~45% waktu
  // animasi frame beranda). Dibaca lewat setTimeout (sesudah frame tergambar, layout sudah bersih) paling sering
  // tiap 140 ms selama digulir, plus sekali lagi sesudah gulir berhenti.
  let antre = false, tBaca = 0, terakhirBaca = 0;
  const bacaNanti = (): void => {
    if (tBaca) return;
    const tunggu = Math.max(0, 140 - (performance.now() - terakhirBaca));
    tBaca = window.setTimeout(() => { tBaca = 0; terakhirBaca = performance.now(); baca(); }, tunggu);
  };
  const jadwal = (): void => { if (antre) return; antre = true; requestAnimationFrame(() => { antre = false; posisi(); bacaNanti(); }); };
  addEventListener('scroll', jadwal, { passive: true });
  addEventListener('resize', () => { ukur(); jadwal(); });
  new ResizeObserver(() => { ukur(); jadwal(); }).observe(document.body);
  // pembuka masih bergerak (lerp) sesudah gulir berhenti: latar dibaca ulang berkala
  setInterval(() => { if (!document.hidden) baca(); }, 350);
  // seret jempol / klik jalur
  type L = { scrollTo(y: number, o: { immediate: boolean }): void };
  const lenis = (): L | undefined => (window as unknown as { __lenis?: L }).__lenis;
  const lompat = (y: number, halusLompat: boolean): void => {
    const l = lenis();
    if (l) l.scrollTo(y, { immediate: !halusLompat });
    else scrollTo({ top: y, behavior: halusLompat ? 'smooth' : 'auto' });
  };
  let seret: { y: number; s: number } | null = null;
  jempol.addEventListener('pointerdown', (e) => { e.preventDefault(); e.stopPropagation(); jempol.setPointerCapture(e.pointerId); seret = { y: e.clientY, s: scrollY }; wadah.classList.add('seret'); });
  jempol.addEventListener('pointermove', (e) => { if (seret) lompat(seret.s + ((e.clientY - seret.y) * maks) / Math.max(1, ruang), false); });
  const lepas = (): void => { seret = null; wadah.classList.remove('seret'); };
  jempol.addEventListener('pointerup', lepas); jempol.addEventListener('pointercancel', lepas);
  wadah.addEventListener('pointerdown', (e) => {
    if (e.target !== wadah) return;
    lompat(klem((e.clientY - ATAS - TINGGI / 2) / Math.max(1, ruang)) * maks, true);
  });
  ukur(); posisi(); baca();
} else if (logo && !bisaBalik) {
  // layar sentuh tanpa backdrop-filter: logo berganti warna utuh mengikuti latar
  const baca = (): void => { const r = logo.getBoundingClientRect(); setLatar(logo, latarDi(r.left + 16, r.top + r.height / 2)); };
  setInterval(() => { if (!document.hidden) baca(); }, 350);
  baca();
}
