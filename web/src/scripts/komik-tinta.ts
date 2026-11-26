// Mesin gulir + parallax pointer untuk beranda komik tinta.
//   .pmb  : pembuka — bingkai menyusut, judul naik, awan naik, tokoh muncul dari bawah, panel kecil masuk
//   .pt   : panel komik — panel naik masuk sambil miring, isi ditarik mundur, [data-masuk] meluncur
//   [data-dalam] : bergeser mengikuti pointer, makin besar makin dekat ke penonton (properti CSS `translate`,
//                  jadi tidak bentrok dengan `transform` milik animasi gulir)
// Event cek:scene (data-bab) untuk musik dan cek:sfx untuk elemen ber-data-sfx.
import { hidupkanSemua } from './gerak';
import { hidupkanBingkaiTinta } from './bingkai-tinta';
import { hidupkanLangitKuas } from './langit-kuas';
import { hidupkanAwanGL, geserAwan as kirimGeserAwan } from './awan-gl';
import { hidupkanAnginKanvas } from './angin-kanvas';
import Lenis from 'lenis';

const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
const klem = (v: number, a = 0, b = 1): number => Math.min(b, Math.max(a, v));
const seg = (p: number, a: number, b: number): number => klem((p - a) / (b - a));
const ease = (t: number): number => 1 - Math.pow(1 - t, 3);
const $ = <T extends Element>(r: ParentNode, s: string): T | null => r.querySelector<T>(s);

// ---------- pembuka ----------
const pmb = $<HTMLElement>(document, '.pmb');
const P = pmb && {
  lekat: $<HTMLElement>(pmb, '.pmb-lekat'), judul: $<HTMLElement>(pmb, '.pmb-judul'),
  awanD: $<HTMLElement>(pmb, '.pmb-awan.depan'),
  tanah: $<SVGElement>(pmb, '.pmb-tanah'), tokoh: $<HTMLElement>(pmb, '.pmb-tokoh'), isi: $<HTMLElement>(pmb, '.pmb-kamera'),
  in1: $<HTMLElement>(pmb, '.pmb-in1'), in2: $<HTMLElement>(pmb, '.pmb-in2'), c1: $<HTMLElement>(pmb, '.pmb-c1'), c2: $<HTMLElement>(pmb, '.pmb-c2'),
};
const bunyi = new Set<string>();
function sfxSekali(kunci: string, nama: string, k: number): void {
  if (k > 0.9 && !bunyi.has(kunci)) { bunyi.add(kunci); dispatchEvent(new CustomEvent('cek:sfx', { detail: nama })); }
  if (k < 0.1) bunyi.delete(kunci);
}
function masuk(el: HTMLElement | null | undefined, k: number, dx: number, dy: number, rot = 0): void {
  if (!el) return;
  el.style.opacity = String(k);
  el.style.transform = `translate(${dx * (1 - k)}px, ${dy * (1 - k)}px) rotate(${rot * (1 - k)}deg)`;
}
// Awan bergolak (SVG viewBox 1600x700, xMidYMax slice, kotak 112% x 70% di dasar .pmb-lekat) punya dua grup:
// .pita (dasar selebar layar) dan .gunung (gundukan + cipratan). Di layar judul pita sudah tampil di dasar layar
// dan puncak gundukan baru mengintip tepat di bawah elemen judul terbawah (tulisan krem tidak boleh tertimpa awan
// krem); saat digulir keduanya naik ke bentuk akhirnya. Nilai dalam satuan viewBox, dihitung ulang saat ukuran berubah.
const PITA_TURUN = 146;
let ukurAwan = '', geserAwan: [number, number] = [PITA_TURUN, PITA_TURUN];
const awanPita = P ? $<SVGGElement>(pmb!, '.pmb-awan .pita') : null, awanGunung = P ? $<SVGGElement>(pmb!, '.pmb-awan .gunung') : null;
function mulaiAwan(): [number, number] {
  const L = P?.lekat;
  if (!L || !P?.awanD) return geserAwan;
  const kunci = `${L.clientWidth}x${L.clientHeight}`;
  if (kunci === ukurAwan) return geserAwan;
  ukurAwan = kunci;
  const W = L.clientWidth * 1.12, Hk = L.clientHeight * 0.7, sk = Math.max(W / 1600, Hk / 700);
  let bawahTeks = 0;
  if (P.judul) for (const c of P.judul.children) {
    const el = c as HTMLElement;
    if (el.hidden || !el.offsetHeight) continue;
    bawahTeks = Math.max(bawahTeks, el.offsetTop + el.offsetHeight);
  }
  // ruang untuk cipratan yang naik dari puncak
  const batas = bawahTeks + L.clientHeight * 0.02 + 50 * sk;
  const atas = Number(P.awanD.dataset['atas'] ?? 200);
  const atasAlami = L.clientHeight - 700 * sk + atas * sk;
  geserAwan = [PITA_TURUN, Math.max(PITA_TURUN, (batas - atasAlami) / sk)];
  return geserAwan;
}
function framePembuka(): void {
  if (!pmb || !P?.lekat) return;
  const r = pmb.getBoundingClientRect();
  if (r.bottom < 0 || r.top > innerHeight) return;
  const p = klem(-r.top / Math.max(1, r.height - innerHeight));
  const hp = innerWidth < 700;
  // 1) layar penuh menyusut jadi panel berbingkai di atas kertas
  const b = ease(seg(p, 0.02, 0.16));
  const sisi = (hp ? 3 : 6.5) * b, atas = (hp ? 9 : 10) * b, bawah = (hp ? 3 : 5) * b;
  P.lekat.style.setProperty('--t', `${atas}svh`); P.lekat.style.setProperty('--b', `${bawah}svh`);
  P.lekat.style.setProperty('--l', `${sisi}vw`); P.lekat.style.setProperty('--r', `${sisi}vw`);
  P.lekat.style.setProperty('--tepi', String(b));
  // 2) judul + form naik dan memudar
  const j = ease(seg(p, 0.03, 0.2));
  if (P.judul) { P.judul.style.transform = `translateY(${-38 * j}svh)`; P.judul.style.opacity = String(1 - j); P.judul.style.visibility = j > 0.98 ? 'hidden' : 'visible'; }
  // 3) awan naik dari bawah memenuhi separuh panel; posisi awalnya di bawah tulisan + tombol judul
  // (tulisan krem tidak terbaca di atas awan krem), dihitung dari ukuran layar
  const a = ease(seg(p, 0.04, 0.34));
  const [mP, mG] = mulaiAwan();
  if (awanGL) kirimGeserAwan((1 - a) * mP, (1 - a) * mG);
  else {
    if (awanPita) awanPita.style.transform = `translateY(${((1 - a) * mP).toFixed(1)}px)`;
    if (awanGunung) awanGunung.style.transform = `translateY(${((1 - a) * mG).toFixed(1)}px)`;
  }
  if (P.awanD) P.awanD.style.transform = `scale(${1 + a * 0.08})`;
  if (P.tanah) P.tanah.style.opacity = String(ease(seg(p, 0.3, 0.42)));
  // 4) detektif muncul dari bawah panel, lalu kamera mendorong pelan
  const t = ease(seg(p, 0.28, 0.55));
  // mulai seluruhnya di bawah bingkai (topi tidak boleh mengintip di layar judul)
  if (P.tokoh) { P.tokoh.style.transform = `translateY(${(1 - t) * 125}%)`; P.tokoh.style.visibility = t > 0 ? 'visible' : 'hidden'; }
  if (P.isi) P.isi.style.transform = `scale(${1 + 0.06 * ease(seg(p, 0.55, 1))})`;
  // 5) panel kecil dan kotak cerita
  const k1 = ease(seg(p, 0.5, 0.6)), k2 = ease(seg(p, 0.58, 0.68)), k3 = ease(seg(p, 0.66, 0.76)), k4 = ease(seg(p, 0.74, 0.84));
  masuk(P.in1, k1, -40, innerHeight * 0.5, -3); sfxSekali('in1', 'whoosh', k1);
  masuk(P.c1, k2, -60, 0);
  masuk(P.in2, k3, 80, -30, 3); sfxSekali('in2', 'phone', k3);
  masuk(P.c2, k4, 0, 40);
}

// ---------- panel komik ----------
interface Pt { el: HTMLElement; panel: HTMLElement | null; lensa: HTMLElement | null; miring: number; m: { el: HTMLElement; a: number; dari: string; sfx: string }[] }
const panel: Pt[] = [...document.querySelectorAll<HTMLElement>('.pt')].map((el) => ({
  el, panel: $<HTMLElement>(el, '.pt-panel'), lensa: $<HTMLElement>(el, '.pt-lensa'), miring: Number(el.dataset['miring'] ?? -1.2),
  m: [...el.querySelectorAll<HTMLElement>('[data-masuk]')].map((x) => ({ el: x, a: Number(x.dataset['masuk']), dari: x.dataset['dari'] ?? 'bawah', sfx: x.dataset['sfx'] ?? '' })),
}));
const arah: Record<string, [number, number, number]> = { kiri: [-70, 0, -2], kanan: [80, -16, 3], atas: [0, -50, 0], bawah: [0, 50, 0] };
function framePanel(): void {
  panel.forEach((a, i) => {
    const r = a.el.getBoundingClientRect();
    if (r.bottom < -innerHeight || r.top > innerHeight * 1.5) return;
    const p = klem(-r.top / Math.max(1, r.height - innerHeight));
    // masuk mulai sebelum panggung menempel: pakai jarak dari bawah layar
    const datang = klem(1 - r.top / innerHeight);
    const k = ease(seg(datang, 0.15, 1));
    if (a.panel) {
      a.panel.style.opacity = String(klem(k * 1.4));
      a.panel.style.transform = `translateY(${(1 - k) * 30}svh) rotate(${a.miring * (1 - k) * 2 + a.miring * 0.25}deg) scale(${0.94 + 0.06 * k})`;
    }
    if (a.lensa) a.lensa.style.transform = `scale(${1.14 - 0.12 * ease(p)}) translateY(${(0.5 - p) * 3}%)`;
    a.m.forEach((m, j) => {
      const km = ease(seg(p, m.a, m.a + 0.12));
      if (m.dari === 'cap') { m.el.style.opacity = String(km); m.el.style.transform = `scale(${1 + 1.4 * (1 - km)}) rotate(${-8 + 4 * (1 - km)}deg)`; }
      else { const [dx, dy, rot] = arah[m.dari] ?? [0, 50, 0]; masuk(m.el, km, dx, dy, rot); }
      if (m.sfx) sfxSekali(`p${i}-${j}`, m.sfx, km);
    });
  });
}

// ---------- bab tangga ----------
// Panel lebih tinggi dari layar: panel naik pelan memperlihatkan bagian bawahnya sambil kamera mendorong jauh ke
// kaki detektif (HP: sedikit menggeser ke monolit). Awan membelah; bulan bergeser lebih pelan dari panel supaya
// tetap terlihat. Detektif diam di anak tangganya (hanya ikut kamera), langkahnya ditunjukkan panel kaki.
const tg = $<HTMLElement>(document, '.tg');
const T = tg && {
  kiri: $<SVGElement>(tg, '.tg-awan.kiri'), kanan: $<SVGElement>(tg, '.tg-awan.kanan'), bulan: $<HTMLElement>(tg, '.tg-bulan'),
  kamera: $<HTMLElement>(tg, '.tg-kamera'), geser: $<HTMLElement>(tg, '.tg-geser'), panel: $<HTMLElement>(tg, '.tg-panel'),
  tokoh: $<HTMLElement>(tg, '.tg-tokoh'),
};
function frameTangga(): void {
  if (!tg || !T) return;
  const r = tg.getBoundingClientRect();
  if (r.bottom < -innerHeight || r.top > innerHeight * 1.5) return;
  const p = klem(-r.top / Math.max(1, r.height - innerHeight));
  const hp = innerWidth < 700;
  const vh = innerHeight / 100;
  const tinggiPanel = (T.panel?.offsetHeight ?? 0) / vh;
  // posisi atas panel (svh): mulai agak ke bawah layar, akhir: dasar panel di 92% layar
  const awal = hp ? 20 : 16, akhir = Math.min(awal, (hp ? 96 : 92) - tinggiPanel);
  const g = ease(seg(p, 0.04, 0.9));
  if (T.geser) T.geser.style.transform = `translateY(${((awal + (akhir - awal) * g) * vh).toFixed(1)}px)`;
  const a = ease(seg(p, 0.02, 0.6));
  if (T.kiri) T.kiri.style.transform = `translate(${-38 * a}%, ${6 * a}%) scale(${1.12 - 0.1 * a})`;
  if (T.kanan) T.kanan.style.transform = `translate(${36 * a}%, ${10 * a}%) scale(${1.1 - 0.08 * a})`;
  // bulan tertinggal dari panel yang naik (tetap di layar), sedikit membesar dan berputar
  if (T.bulan) T.bulan.style.transform = `translateY(${(hp ? 10 : 22) * g * vh}px) rotate(${-10 * g}deg) scale(${1 + 0.08 * g})`;
  // zoom maksimum dihitung dari ukuran layar: puncak topi detektif tidak boleh naik melewati 10% atas layar
  // saat panel sudah di posisi akhirnya (asal zoom di 92% tinggi panel, lihat transform-origin .tg-kamera)
  const H = T.panel?.offsetHeight ?? 1;
  const atasTokoh = T.tokoh ? T.tokoh.offsetTop / H : 0.45;
  const sMaks = Math.max(1, (akhir * vh + 0.92 * H - 10 * vh) / ((0.92 - atasTokoh) * H));
  const k = ease(seg(p, 0.1, 1));
  const s = Math.min(1 + (hp ? 0.2 : 0.42) * k, sMaks);
  if (T.kamera) T.kamera.style.transform = `translateX(${hp ? -10 * k : 0}%) scale(${s.toFixed(4)})`;
}

// ---------- bab untuk musik ----------
const bab = [...document.querySelectorAll<HTMLElement>('[data-bab]')];
let babAktif = 0;
function frameBab(): void {
  let terbanyak = 0, baru = babAktif;
  for (const el of bab) {
    const r = el.getBoundingClientRect();
    const tampak = Math.min(r.bottom, innerHeight) - Math.max(r.top, 0);
    if (tampak > terbanyak) { terbanyak = tampak; baru = Number(el.dataset['bab']); }
  }
  if (baru !== babAktif) { babAktif = baru; dispatchEvent(new CustomEvent('cek:scene', { detail: babAktif })); }
}

// ---------- parallax pointer ----------
const lapis = [...document.querySelectorAll<HTMLElement>('[data-dalam]')].map((el) => ({ el, d: Number(el.dataset['dalam']) }));
let tx = 0, ty = 0, x = 0, y = 0, jalanPtr = false;
function framePointer(): void {
  x += (tx - x) * 0.07; y += (ty - y) * 0.07;
  for (const l of lapis) l.el.style.translate = `${(-x * l.d * 34).toFixed(2)}px ${(-y * l.d * 22).toFixed(2)}px`;
  if (Math.abs(tx - x) + Math.abs(ty - y) > 0.001) requestAnimationFrame(framePointer); else jalanPtr = false;
}

let antre = false;
const gulir = (): void => { if (!antre) { antre = true; requestAnimationFrame(() => { antre = false; framePembuka(); framePanel(); frameTangga(); frameBab(); }); } };

// Animasi CSS (awan, angin, denyut, mata, dst.) dihentikan di bagian yang tidak terlihat: hemat GPU/CPU.
const luar = new IntersectionObserver((es) => es.forEach((e) => e.target.classList.toggle('luar-layar', !e.isIntersecting)), { rootMargin: '200px 0px' });
document.querySelectorAll('.pmb, .pt').forEach((el) => luar.observe(el));
// Gulir halus (mouse/trackpad): roda mouse melompat 100 px per tik sehingga animasi gulir terlihat patah-patah;
// Lenis menghaluskan posisi gulir asli, jadi semua animasi masuk, panel lengket, dan parallax ikut mulus.
// Layar sentuh sudah halus bawaan, tidak disentuh.
if (!reduce && matchMedia('(pointer: fine)').matches) {
  const lenis = new Lenis({ lerp: 0.1, wheelMultiplier: 1, smoothWheel: true });
  const putar = (t: number): void => { lenis.raf(t); requestAnimationFrame(putar); };
  requestAnimationFrame(putar);
}
const awanGL = hidupkanAwanGL();
hidupkanSemua();
hidupkanBingkaiTinta();
hidupkanLangitKuas();
hidupkanAnginKanvas();
// video tinta (jalan/menengok/potret) hanya diputar saat terlihat
// WebKit (Safari, semua browser iOS) tidak menampilkan alpha VP9: video.alfa ditukar ke WebP animasinya
const ua = navigator.userAgent;
if (/AppleWebKit/.test(ua) && !/Chrome\/|Chromium|Android/.test(ua)) {
  document.querySelectorAll<HTMLVideoElement>('video.alfa[data-webp]').forEach((v) => {
    const img = new Image(v.width, v.height);
    img.src = reduce ? v.poster : v.dataset['webp']!; img.alt = v.getAttribute('aria-label') ?? ''; img.decoding = 'async'; img.loading = 'lazy';
    v.replaceWith(img);
  });
}
const video = [...document.querySelectorAll<HTMLVideoElement>('video.putar')];
if (!reduce) {
  const io = new IntersectionObserver((es) => es.forEach((e) => {
    const v = e.target as HTMLVideoElement;
    if (e.isIntersecting) v.play().catch(() => {}); else v.pause();
  }), { rootMargin: '120px 0px' });
  video.forEach((v) => io.observe(v));
}
if (reduce) {
  document.documentElement.classList.add('tenang');
  if (P?.lekat) for (const el of [P.in1, P.in2, P.c1, P.c2]) if (el) el.style.opacity = '1';
} else {
  addEventListener('scroll', gulir, { passive: true });
  addEventListener('resize', gulir);
  gulir();
  if (matchMedia('(pointer: fine)').matches) {
    addEventListener('pointermove', (e) => {
      tx = (e.clientX / innerWidth) * 2 - 1; ty = (e.clientY / innerHeight) * 2 - 1;
      if (!jalanPtr) { jalanPtr = true; requestAnimationFrame(framePointer); }
    }, { passive: true });
  }
}
