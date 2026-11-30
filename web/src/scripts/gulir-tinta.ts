export {};
// Penanda gulir tinta (pengganti scrollbar bawaan di layar ber-mouse) + warna kop yang mengikuti latar.
// - Jempol = pil merah bergaris tinta yang "mendidih" (garisnya bergetar 8x per detik seperti animasi gambar
//   tangan) walau tidak digulir. Bisa diseret dan tracknya bisa diklik.
// - Jempol dan logo membaca latar di bawahnya (elementsFromPoint -> data-latar atau warna latar elemen) lalu
//   berganti warna: di atas merah jadi krem, di atas gelap garisnya krem, di atas kertas merah bergaris tinta.
type Latar = 'terang' | 'gelap' | 'merah';
const html = document.documentElement;
const wadah = document.querySelector<HTMLElement>('.gulir-tinta');
const logo = document.querySelector<HTMLElement>('.kop .logo');
const halus = matchMedia('(pointer: fine)').matches;
const diam = matchMedia('(prefers-reduced-motion: reduce)').matches;

// ---------- baca latar ----------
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

// ---------- bentuk pil bergetar ----------
let S = 1;
const acak = (): number => { S = (S * 1664525 + 1013904223) >>> 0; return S / 4294967296; };
const f = (n: number): string => n.toFixed(1);
function kurva(p: [number, number][]): string {
  // Catmull-Rom tertutup -> Bezier kubik: garis lunak yang tetap tampak digambar tangan
  const n = p.length;
  let d = `M${f(p[0]![0])},${f(p[0]![1])}`;
  for (let i = 0; i < n; i++) {
    const a = p[(i - 1 + n) % n]!, b = p[i]!, c = p[(i + 1) % n]!, e = p[(i + 2) % n]!;
    d += `C${f(b[0] + (c[0] - a[0]) / 6)},${f(b[1] + (c[1] - a[1]) / 6)} ${f(c[0] - (e[0] - b[0]) / 6)},${f(c[1] - (e[1] - b[1]) / 6)} ${f(c[0])},${f(c[1])}`;
  }
  return d + 'Z';
}
const LEBAR = 13, TEPI = 4;
function pil(h: number, benih: number): { isi: string; kilau: string } {
  S = benih * 9973 + 7;
  const r = LEBAR / 2, cx = TEPI + r, y0 = TEPI + r, y1 = TEPI + h - r;
  const goyang = (): number => (acak() - 0.5) * 1.3;
  const p: [number, number][] = [];
  const langkah = Math.max(2, Math.round((y1 - y0) / 9));
  for (let i = 0; i < langkah; i++) { const y = y0 + ((y1 - y0) * i) / langkah; p.push([cx + r + goyang(), y + goyang()]); }
  for (let i = 0; i < 6; i++) { const t = (Math.PI * i) / 6; p.push([cx + r * Math.cos(t) + goyang(), y1 + r * Math.sin(t) + goyang()]); }
  for (let i = 0; i < langkah; i++) { const y = y1 - ((y1 - y0) * i) / langkah; p.push([cx - r + goyang(), y + goyang()]); }
  for (let i = 0; i < 6; i++) { const t = Math.PI + (Math.PI * i) / 6; p.push([cx + r * Math.cos(t) + goyang(), y0 + r * Math.sin(t) + goyang()]); }
  const kx = cx - r * 0.42, ka = y0 + 1, kb = y0 + Math.min(h * 0.38, Math.max(8, h - LEBAR - 6));
  const kilau = `M${f(kx + goyang() * 0.5)},${f(ka)}Q${f(kx + goyang())},${f((ka + kb) / 2)} ${f(kx + goyang() * 0.5)},${f(kb)}`;
  return { isi: kurva(p), kilau };
}

if (wadah && halus) {
  const svg = wadah.querySelector<SVGSVGElement>('.gt-jempol')!;
  const isi = svg.querySelector<SVGPathElement>('.gt-isi')!;
  const kilau = svg.querySelector<SVGPathElement>('.gt-kilau')!;
  html.classList.add('gulir-kustom');
  const ATAS = 8, BAWAH = 8;
  let tinggiJ = 0, ruang = 0, maks = 1, bentuk: { isi: string; kilau: string }[] = [], ke = 0;
  const ukur = (): void => {
    const vh = innerHeight, dok = document.documentElement.scrollHeight;
    maks = Math.max(1, dok - vh);
    const jalur = vh - ATAS - BAWAH;
    const h = Math.round(Math.max(96, Math.min(jalur * 0.5, (jalur * vh) / dok)));
    wadah.hidden = dok <= vh + 2;
    if (h !== tinggiJ) {
      tinggiJ = h;
      svg.setAttribute('width', String(LEBAR + TEPI * 2));
      svg.setAttribute('height', String(h + TEPI * 2));
      svg.setAttribute('viewBox', `0 0 ${LEBAR + TEPI * 2} ${h + TEPI * 2}`);
      bentuk = [0, 1, 2].map((i) => pil(h, i + 1));
      gambar();
    }
    ruang = jalur - tinggiJ;
  };
  const gambar = (): void => { const b = bentuk[ke % bentuk.length]; if (b) { isi.setAttribute('d', b.isi); kilau.setAttribute('d', b.kilau); } };
  let yJ = 0;
  const posisi = (): void => {
    yJ = ATAS - TEPI + (klem(scrollY / maks) * ruang);
    svg.style.transform = `translate3d(0,${yJ.toFixed(1)}px,0)`;
  };
  const klem = (v: number): number => Math.min(1, Math.max(0, v));
  const baca = (): void => {
    setLatar(wadah, latarDi(innerWidth - 8, Math.min(innerHeight - 2, yJ + TEPI + tinggiJ / 2)));
    if (logo) { const r = logo.getBoundingClientRect(); setLatar(logo, latarDi(r.left + 16, r.top + r.height / 2)); }
  };
  let antre = false;
  const jadwal = (): void => { if (antre) return; antre = true; requestAnimationFrame(() => { antre = false; posisi(); baca(); }); };
  addEventListener('scroll', jadwal, { passive: true });
  addEventListener('resize', () => { ukur(); jadwal(); });
  new ResizeObserver(() => { ukur(); jadwal(); }).observe(document.body);
  // garis mendidih ~8 fps; latar dibaca ulang tiap ~0,3 dtk (pembuka masih bergerak sesudah gulir berhenti)
  let lalu = 0, tik = 0;
  const denyut = (ms: number): void => {
    if (!document.hidden && ms - lalu > 125) {
      lalu = ms; tik++;
      if (!diam) { ke++; gambar(); }
      if (tik % 3 === 0) baca();
    }
    requestAnimationFrame(denyut);
  };
  requestAnimationFrame(denyut);
  // seret jempol / klik jalur
  const lenis = (): { scrollTo(y: number, o: { immediate: boolean }): void } | undefined => (window as unknown as { __lenis?: never }).__lenis;
  const ke_ = (y: number): void => { const l = lenis(); if (l) l.scrollTo(y, { immediate: true }); else scrollTo(0, y); };
  let seret: { y: number; s: number } | null = null;
  svg.addEventListener('pointerdown', (e) => { e.preventDefault(); e.stopPropagation(); svg.setPointerCapture(e.pointerId); seret = { y: e.clientY, s: scrollY }; wadah.classList.add('seret'); });
  svg.addEventListener('pointermove', (e) => { if (seret) ke_(seret.s + ((e.clientY - seret.y) * maks) / Math.max(1, ruang)); });
  const lepas = (): void => { seret = null; wadah.classList.remove('seret'); };
  svg.addEventListener('pointerup', lepas); svg.addEventListener('pointercancel', lepas);
  wadah.addEventListener('pointerdown', (e) => {
    if (e.target !== wadah) return;
    const t = klem((e.clientY - ATAS - tinggiJ / 2) / Math.max(1, ruang));
    const l = lenis(); if (l) l.scrollTo(t * maks, { immediate: false }); else scrollTo({ top: t * maks, behavior: 'smooth' });
  });
  ukur(); posisi(); baca();
} else if (logo) {
  // layar sentuh: scrollbar bawaan tetap, logo tetap mengikuti latar
  let antre = false;
  const baca = (): void => { const r = logo.getBoundingClientRect(); setLatar(logo, latarDi(r.left + 16, r.top + r.height / 2)); };
  addEventListener('scroll', () => { if (antre) return; antre = true; requestAnimationFrame(() => { antre = false; baca(); }); }, { passive: true });
  setInterval(() => { if (!document.hidden) baca(); }, 400);
  baca();
}
