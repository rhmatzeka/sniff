// Mesin gulir + parallax pointer untuk beranda komik tinta.
//   .pmb  : pembuka — bingkai menyusut, judul naik, awan naik, tokoh muncul dari bawah, panel kecil masuk
//   .pt   : panel komik — panel naik masuk sambil miring, isi ditarik mundur, [data-masuk] meluncur
//   [data-dalam] : bergeser mengikuti pointer, makin besar makin dekat ke penonton (properti CSS `translate`,
//                  jadi tidak bentrok dengan `transform` milik animasi gulir)
// Event cek:scene (data-bab) untuk musik dan cek:sfx untuk elemen ber-data-sfx.
import { hidupkanSemua } from './gerak';
import { hidupkanBingkaiTinta } from './bingkai-tinta';
import Lenis from 'lenis';
import { hidupkanLangitKuas } from './langit-kuas';
import { hidupkanAwanGL, geserAwan as kirimGeserAwan } from './awan-gl';
import { hidupkanAnginKanvas } from './angin-kanvas';
import { hidupkanTintaNaik } from './tinta-naik';
import { hidupkanAulaGL } from './aula-gl';
import { hidupkanAkhir } from './akhir';
import { gulirY, aturGulirY } from './gulir-y';

const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
// animasi masuk digerakkan gulir oleh CSS (global.css, @supports animation-timeline) kalau browser mendukung
const stl = !reduce && CSS.supports('animation-timeline: view()');
const halusRoda = !reduce && matchMedia('(pointer: fine)').matches;
if (stl) document.documentElement.classList.add('stl');
document.querySelectorAll<HTMLElement>('[data-masuk]').forEach((el) => el.style.setProperty('--a', el.dataset['masuk'] ?? '0'));
const klem = (v: number, a = 0, b = 1): number => Math.min(b, Math.max(a, v));
const seg = (p: number, a: number, b: number): number => klem((p - a) / (b - a));
const ease = (t: number): number => 1 - Math.pow(1 - t, 3);
const $ = <T extends Element>(r: ParentNode, s: string): T | null => r.querySelector<T>(s);

// Posisi tiap bagian disimpan (diukur ulang hanya saat ukuran halaman berubah), jadi per frame tidak ada
// getBoundingClientRect yang memaksa layout di tengah penulisan style (layout thrashing).
const geoCache = new Map<Element, [number, number]>();
let geoVersi = 0;
const ukurUlang = (): void => { geoCache.clear(); geoVersi++; };
new ResizeObserver(ukurUlang).observe(document.body);
addEventListener('resize', ukurUlang);
/** Seperti getBoundingClientRect (top/bottom/height) tapi dari cache + scrollY. */
function kotak(el: Element): { top: number; bottom: number; height: number } {
  let g = geoCache.get(el);
  if (!g) { const r = el.getBoundingClientRect(); g = [r.top + window.scrollY, r.height]; geoCache.set(el, g); }
  const top = g[0] - gulirY();
  return { top, bottom: top + g[1], height: g[1] };
}
// tulis style hanya kalau nilainya berubah (menghindari hitung ulang style yang sia-sia)
const tulisan = new WeakMap<HTMLElement | SVGElement, Record<string, string>>();
function gaya(el: HTMLElement | SVGElement | null | undefined, prop: string, nilai: string): void {
  if (!el) return;
  let m = tulisan.get(el); if (!m) { m = {}; tulisan.set(el, m); }
  if (m[prop] === nilai) return;
  m[prop] = nilai;
  if (prop.startsWith('--')) el.style.setProperty(prop, nilai); else (el.style as unknown as Record<string, string>)[prop] = nilai;
}

// ---------- pembuka ----------
const pmb = $<HTMLElement>(document, '.pmb');
const P = pmb && {
  lekat: $<HTMLElement>(pmb, '.pmb-lekat'), judul: $<HTMLElement>(pmb, '.pmb-judul'),
  awanD: $<HTMLElement>(pmb, '.pmb-awan.depan'),
  tanah: $<SVGElement>(pmb, '.pmb-tanah'), isiPanel: $<HTMLElement>(pmb, '.pmb-isi'), tepi: $<HTMLElement>(pmb, '.pmb-tepi'), tokoh: $<HTMLElement>(pmb, '.pmb-tokoh'), isi: $<HTMLElement>(pmb, '.pmb-kamera'),
  in1: $<HTMLElement>(pmb, '.pmb-in1'), in2: $<HTMLElement>(pmb, '.pmb-in2'), c1: $<HTMLElement>(pmb, '.pmb-c1'), c2: $<HTMLElement>(pmb, '.pmb-c2'),
};
const bunyi = new Set<string>();
// Komponen kecil (kotak cerita, balon, panel kecil, cap) masuk SEKALI dengan transisi CSS berbasis waktu begitu
// gulir melewati titik masuknya, lalu diam di tempat (tidak ikut maju-mundur bersama gulir) seperti referensi.
// Kembali tersembunyi kalau digulir balik ke atas titik itu.
// Laju gulir (px/dtk, diperhalus): kalau digulir CEPAT, komponen yang masuk langsung tampil tanpa transisi. Dengan
// fade 0,4-0,55 dtk + jeda berurutan, kotak cerita/panel kecil masih setengah transparan saat sudah di tengah layar
// = terasa "belum kerender" walau semua aset sudah dimuat. Digulir pelan: animasi masuk tetap seperti biasa.
let laju = 0, yLalu = gulirY(), tLalu = performance.now();
addEventListener('scroll', () => {
  const t = performance.now(), y = gulirY(), dt = Math.max(1, t - tLalu);
  laju = Math.max(Math.abs(y - yLalu) / dt * 1000, laju * Math.exp(-dt / 180));
  yLalu = y; tLalu = t;
}, { passive: true });
const CEPAT = 1800;
const cepat = (): boolean => laju * Math.exp(-(performance.now() - tLalu) / 180) > CEPAT;
function picu(el: HTMLElement | null | undefined, tampil: boolean, kunci: string, sfx = ''): void {
  if (!el) return;
  const kini = el.classList.contains('tampil');
  if (tampil === kini) return;
  if (tampil && cepat()) {
    el.classList.add('langsung');
    requestAnimationFrame(() => requestAnimationFrame(() => el.classList.remove('langsung')));
  }
  el.classList.toggle('tampil', tampil);
  if (tampil && sfx && !bunyi.has(kunci)) { bunyi.add(kunci); dispatchEvent(new CustomEvent('cek:sfx', { detail: sfx })); }
  if (!tampil) bunyi.delete(kunci);
}
// Awan bergolak (SVG viewBox 1600x700, xMidYMax slice, kotak 112% x 70% di dasar .pmb-lekat) punya dua grup:
// .pita (dasar selebar layar) dan .gunung (gundukan + cipratan). Di layar judul pita sudah tampil di dasar layar
// dan puncak gundukan baru mengintip tepat di bawah elemen judul terbawah (tulisan krem tidak boleh tertimpa awan
// krem); saat digulir keduanya naik ke bentuk akhirnya. Nilai dalam satuan viewBox, dihitung ulang saat ukuran berubah.
const PITA_TURUN = 146;
let awanVersi = -1;
let ukurAwan = '', geserAwan: [number, number] = [PITA_TURUN, PITA_TURUN];
const awanPita = P ? $<SVGGElement>(pmb!, '.pmb-awan .pita') : null, awanGunung = P ? $<SVGGElement>(pmb!, '.pmb-awan .gunung') : null;
// hitung ulang saat isi judul berubah ukuran (font web termuat, ukuran huruf HP, status cek tampil, dsb.)
if (P?.judul) {
  const ro = new ResizeObserver(() => { ukurAwan = ''; gulir(); });
  for (const c of P.judul.children) ro.observe(c);
}
function mulaiAwan(): [number, number] {
  const L = P?.lekat;
  if (!L || !P?.awanD) return geserAwan;
  // ukuran wadah hanya dibaca ulang kalau geometri halaman berubah (clientWidth di tengah frame = layout dipaksa)
  if (ukurAwan && awanVersi === geoVersi) return geserAwan;
  awanVersi = geoVersi;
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
  // ruang untuk cipratan yang naik dari puncak. Di layar judul awan hanya MENGINTIP di dasar layar
  // (puncak gundukan >= 80% tinggi layar, pita >= 91%), baru naik saat digulir: awan yang sudah setinggi
  // tombol di tampilan awal terlihat berat (masukan user 2026-11-30)
  const batas = bawahTeks + L.clientHeight * 0.02 + 50 * sk;
  const batasGunung = Math.max(batas, L.clientHeight * 0.8), batasPita = Math.max(batas, L.clientHeight * 0.91);
  const atas = Number(P.awanD.dataset['atas'] ?? 200);
  const atasAlami = L.clientHeight - 700 * sk + atas * sk;
  // tepi atas pita alami = garis pita (434) dikurangi tonjolan + cipratan (~80 satuan)
  const pitaAlami = L.clientHeight - 700 * sk + (434 - 80) * sk;
  const gP = Math.max(PITA_TURUN, (batasPita - pitaAlami) / sk);
  geserAwan = [gP, Math.max(gP, (batasGunung - atasAlami) / sk)];
  return geserAwan;
}
let pHalus = 0, lanjutPembuka = false;
const easeIO = (t: number): number => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
function framePembuka(): void {
  if (!pmb || !P?.lekat) return;
  const r = kotak(pmb);
  if (r.bottom < 0 || r.top > innerHeight) return;
  // kemajuan gulir diperhalus (lerp per frame): roda mouse melompat ~100 px per tik, jadi tanpa ini bingkai
  // mengecil patah-patah; bagian ini lengket sehingga ketinggalan sedikit tidak menggeser isi
  const target = klem(-r.top / Math.max(1, r.height - innerHeight));
  pHalus = reduce || halusRoda ? target : pHalus + (target - pHalus) * 0.14;
  if (Math.abs(target - pHalus) < 0.0004) pHalus = target; else lanjutPembuka = true;
  const p = pHalus;
  const hp = innerWidth < 700;
  // 1) layar penuh menyusut jadi panel berbingkai di atas kertas (pelan: sepertiga awal bagian)
  const b = easeIO(seg(p, 0.03, 0.44));
  const sisi = (hp ? 3 : 6.5) * b, atas = (hp ? 9 : 10) * b, bawah = (hp ? 3 : 5) * b;
  // ditulis langsung ke dua elemen pemakainya (bukan variabel CSS di wadah: itu menghitung ulang style seluruh isi pembuka)
  gaya(P.isiPanel, 'clipPath', `inset(${atas.toFixed(2)}svh ${sisi.toFixed(2)}vw ${bawah.toFixed(2)}svh ${sisi.toFixed(2)}vw)`);
  // bingkai: kotak akhir tetap (CSS .js .pmb-tepi), dipetakan ke kotak saat ini (compositor saja)
  const sF = hp ? 3 : 6.5, aF = hp ? 9 : 10, bF = hp ? 3 : 5;
  gaya(P.tepi, 'transform', `translate(${(sisi - sF).toFixed(3)}vw,${(atas - aF).toFixed(3)}svh) scale(${((100 - 2 * sisi) / (100 - 2 * sF)).toFixed(4)},${((100 - atas - bawah) / (100 - aF - bF)).toFixed(4)})`);
  gaya(P.tepi, 'opacity', b.toFixed(3));
  // 2) judul + form naik dan memudar
  const j = easeIO(seg(p, 0.05, 0.4));
  document.documentElement.classList.toggle('judul-tampak', j < 0.6);
  document.documentElement.classList.toggle('judul-lewat', j >= 0.6);
  if (P.judul) { gaya(P.judul, 'transform', `translateY(${-38 * j}svh)`); gaya(P.judul, 'opacity', String(1 - j)); gaya(P.judul, 'visibility', j > 0.98 ? 'hidden' : 'visible'); }
  // 3) awan naik dari bawah memenuhi separuh panel; posisi awalnya di bawah tulisan + tombol judul
  // (tulisan krem tidak terbaca di atas awan krem), dihitung dari ukuran layar
  const a = ease(seg(p, 0.08, 0.6));
  const [mP, mG] = mulaiAwan();
  if (awanGL) kirimGeserAwan((1 - a) * mP, (1 - a) * mG);
  else {
    if (awanPita) gaya(awanPita, 'transform', `translateY(${((1 - a) * mP).toFixed(1)}px)`);
    if (awanGunung) gaya(awanGunung, 'transform', `translateY(${((1 - a) * mG).toFixed(1)}px)`);
  }
  if (P.awanD) gaya(P.awanD, 'transform', `scale(${1 + a * 0.08})`);
  if (P.tanah) gaya(P.tanah, 'opacity', String(ease(seg(p, 0.42, 0.62))));
  // 4) detektif muncul dari bawah panel, lalu kamera mendorong pelan
  // naik bersamaan dengan awan (seperti referensi: tudung tokoh sudah muncul selagi awan naik), tidak ada jeda kosong
  const t = ease(seg(p, 0.26, 0.72));
  // mulai seluruhnya di bawah bingkai (topi tidak boleh mengintip di layar judul)
  if (P.tokoh) { gaya(P.tokoh, 'transform', `translateY(${(1 - t) * 125}%)`); gaya(P.tokoh, 'visibility', t > 0 ? 'visible' : 'hidden'); }
  if (P.isi) gaya(P.isi, 'transform', `scale(${1 + 0.06 * ease(seg(p, 0.76, 1))})`);
  // 5) panel kecil dan kotak cerita
  // keempat komponen masuk sendiri berurutan (jeda waktu di CSS) begitu detektif hampir sampai, tidak perlu digulir satu-satu
  const kini = p >= 0.76;
  picu(P.in1, kini, 'in1', 'whoosh');
  picu(P.c1, kini, 'c1');
  picu(P.in2, kini, 'in2', 'phone');
  picu(P.c2, kini, 'c2');
}

// ---------- panel komik ----------
interface Pt { el: HTMLElement; panel: HTMLElement | null; lensa: HTMLElement | null; miring: number; m: { el: HTMLElement; a: number; dari: string; sfx: string }[] }
document.querySelectorAll<HTMLElement>('.pt').forEach((el) => el.querySelector<HTMLElement>('.pt-panel')?.style.setProperty('--m', el.dataset['miring'] ?? '-1.2'));
const panel: Pt[] = [...document.querySelectorAll<HTMLElement>('.pt')].map((el) => ({
  el, panel: $<HTMLElement>(el, '.pt-panel'), lensa: $<HTMLElement>(el, '.pt-lensa'), miring: Number(el.dataset['miring'] ?? -1.2),
  m: [...el.querySelectorAll<HTMLElement>('[data-masuk]')].map((x) => ({ el: x, a: Number(x.dataset['masuk']), dari: x.dataset['dari'] ?? 'bawah', sfx: x.dataset['sfx'] ?? '' })),
}));
function framePanel(): void {
  panel.forEach((a) => {
    const r = kotak(a.el);
    if (r.bottom < -innerHeight || r.top > innerHeight * 1.5) return;
    const p = klem(-r.top / Math.max(1, r.height - innerHeight));
    // masuk mulai sebelum panggung menempel: pakai jarak dari bawah layar
    const datang = klem(1 - r.top / innerHeight);
    const k = ease(seg(datang, 0.15, 1));
    if (a.panel && !stl && !a.el.classList.contains('po')) {
      gaya(a.panel, 'opacity', String(klem(k * 1.4)));
      gaya(a.panel, 'transform', `translateY(${(1 - k) * 30}svh) rotate(${a.miring * (1 - k) * 2 + a.miring * 0.25}deg) scale(${0.94 + 0.06 * k})`);
    }
    if (a.lensa && !stl) gaya(a.lensa, 'transform', `scale(${1.14 - 0.12 * ease(p)}) translateY(${(0.5 - p) * 3}%)`);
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
  tokoh: $<HTMLElement>(tg, '.tg-tokoh'), darat: $<HTMLElement>(tg, '.tg-darat'),
};
const tgGeo = { versi: -1, H: 1, atasTokoh: 0.45 };
function frameTangga(): void {
  // HP: bagian tidak menempel dan gerak awan digerakkan CSS (global.css); JS di sini hanya untuk desktop
  if (!tg || !T || innerWidth < 700) return;
  const r = kotak(tg);
  if (r.bottom < -innerHeight || r.top > innerHeight * 1.5) return;
  const p = klem(-r.top / Math.max(1, r.height - innerHeight));
  const hp = innerWidth < 700;
  const vh = innerHeight / 100;
  // ukuran panel + posisi tokoh hanya berubah saat ukuran halaman berubah: dibaca sekali per versi geometri
  // (offsetHeight/offsetTop di tengah frame sesudah style ditulis = layout dipaksa)
  if (tgGeo.versi !== geoVersi) {
    tgGeo.versi = geoVersi;
    tgGeo.H = T.panel?.offsetHeight ?? 1;
    tgGeo.atasTokoh = T.tokoh ? ((T.darat?.offsetTop ?? 0) + T.tokoh.offsetTop) / Math.max(1, tgGeo.H) : 0.45;
  }
  const tinggiPanel = tgGeo.H / vh;
  // posisi atas panel (svh): mulai agak ke bawah layar, akhir: dasar panel di 92% layar
  const awal = hp ? 20 : 16, akhir = Math.min(awal, (hp ? 96 : 92) - tinggiPanel);
  const g = ease(seg(p, 0.04, 0.9));
  if (T.geser && !hp) gaya(T.geser, 'transform', `translateY(${((awal + (akhir - awal) * g) * vh).toFixed(1)}px)`);
  const a = ease(seg(p, 0.02, 0.6));
  if (T.kiri) gaya(T.kiri, 'transform', `translate(${-38 * a}%, ${6 * a}%) scale(${1.12 - 0.1 * a})`);
  if (T.kanan) gaya(T.kanan, 'transform', `translate(${36 * a}%, ${10 * a}%) scale(${1.1 - 0.08 * a})`);
  // bulan tertinggal dari panel yang naik (tetap di layar), sedikit membesar dan berputar
  if (T.bulan) gaya(T.bulan, 'transform', `translateY(${(hp ? 10 : 22) * g * vh}px) rotate(${-10 * g}deg) scale(${1 + 0.08 * g})`);
  // zoom maksimum dihitung dari ukuran layar: puncak topi detektif tidak boleh naik melewati 10% atas layar
  // saat panel sudah di posisi akhirnya (asal zoom di 92% tinggi panel, lihat transform-origin .tg-kamera)
  const H = tgGeo.H, atasTokoh = tgGeo.atasTokoh;
  const sMaks = Math.max(1, (akhir * vh + 0.92 * H - 10 * vh) / ((0.92 - atasTokoh) * H));
  const k = ease(seg(p, 0.1, 1));
  const s = Math.min(1 + (hp ? 0.2 : 0.42) * k, sMaks);
  if (T.kamera) gaya(T.kamera, 'transform', `scale(${s.toFixed(4)})`);
}

// ---------- bab portal ----------
// Bingkai bergulir biasa; adegan bergeser pelan di dalamnya. Dengan dukungan scroll timeline CSS yang
// menggerakkannya (PanelPortal.astro); di sini cadangan untuk browser lain, langsung tanpa lerp (sinkron gulir).
const po = $<HTMLElement>(document, '.po');
const poGulir = po ? $<HTMLElement>(po, '.po-gulir') : null;
function framePortal(): void {
  if (!po || !poGulir || stl) return;
  const r = kotak(po);
  if (r.bottom < -innerHeight || r.top > innerHeight * 1.5) return;
  // tepi atas bingkai dari dasar (0) ke puncak layar (1)
  const g = poGulir.parentElement!.parentElement!.parentElement!;   // .po-geser
  const c = klem((innerHeight - g.getBoundingClientRect().top) / innerHeight);
  gaya(poGulir, 'transform', `translateY(${(-18.9 + 25.7 * c).toFixed(2)}%)`);
}

// ---------- bab untuk musik ----------
const bab = [...document.querySelectorAll<HTMLElement>('[data-bab]')];
let babAktif = 0;
function frameBab(): void {
  let terbanyak = 0, baru = babAktif;
  for (const el of bab) {
    const r = kotak(el);
    const tampak = Math.min(r.bottom, innerHeight) - Math.max(r.top, 0);
    if (tampak > terbanyak) { terbanyak = tampak; baru = Number(el.dataset['bab']); }
  }
  if (baru !== babAktif) { babAktif = baru; dispatchEvent(new CustomEvent('cek:scene', { detail: babAktif })); }
}

// ---------- parallax pointer ----------
// Hanya lapisan di bagian yang sedang terlihat (bagian lain bertanda .luar-layar) yang ditulis, dan hanya kalau
// nilainya berubah: dulu SEMUA lapisan di halaman ditulis tiap frame = hitung ulang gaya 10-16% waktu frame.
const lapis = [...document.querySelectorAll<HTMLElement>('[data-dalam]')].map((el) => ({ el, d: Number(el.dataset['dalam']), bag: el.closest<HTMLElement>('.pmb, .pt'), lalu: '' }));
let tx = 0, ty = 0, x = 0, y = 0, jalanPtr = false;
function framePointer(): void {
  x += (tx - x) * 0.07; y += (ty - y) * 0.07;
  for (const l of lapis) {
    if (l.bag?.classList.contains('luar-layar')) continue;
    const v = `${(-x * l.d * 34).toFixed(1)}px ${(-y * l.d * 22).toFixed(1)}px`;
    if (v !== l.lalu) { l.lalu = v; l.el.style.translate = v; }
  }
  if (Math.abs(tx - x) + Math.abs(ty - y) > 0.002) requestAnimationFrame(framePointer); else jalanPtr = false;
}

let antre = false;
const semuaFrame = (): void => {
  lanjutPembuka = false;
  framePembuka(); framePanel(); frameTangga(); framePortal(); frameBab();
  if (lanjutPembuka) gulir();   // lerp pembuka belum sampai: frame berikutnya
};
const gulir = (): void => { if (!antre) { antre = true; requestAnimationFrame(() => { antre = false; semuaFrame(); }); } };

// Animasi CSS (awan, angin, denyut, mata, dst.) dihentikan di bagian yang tidak terlihat: hemat GPU/CPU.
// Dijeda lewat Web Animations API, hanya animasi CSS berbasis waktu (awan, denyut, mata, putaran...); animasi yang
// digerakkan gulir (timeline bukan document.timeline) tidak disentuh supaya tidak beku lalu melompat.
const jedaAnimasi = (bag: Element, jeda: boolean): void => {
  for (const a of bag.getAnimations({ subtree: true })) {
    if (!(a instanceof CSSAnimation) || a.timeline !== document.timeline) continue;
    if (jeda) { if (a.playState === 'running') a.pause(); } else if (a.playState === 'paused') a.play();
  }
};
const luar = new IntersectionObserver((es) => es.forEach((e) => {
  const keluar = !e.isIntersecting;
  if (e.target.classList.contains('luar-layar') === keluar) return;
  e.target.classList.toggle('luar-layar', keluar);
  jedaAnimasi(e.target, keluar);
}), { rootMargin: '200px 0px' });
document.querySelectorAll('.pmb, .pt').forEach((el) => luar.observe(el));
// Roda mouse melompat ~100 px per tik; tanpa penghalus, adegan parallax (portal, pembuka) tersentak tiap tik.
// Lenis hanya untuk roda/trackpad (layar sentuh tetap gulir bawaan). Pembuka tidak lagi memakai lerp sendiri.
if (halusRoda) {
  const lenis = new Lenis({ lerp: 0.14, wheelMultiplier: 1, smoothWheel: true, syncTouch: false });
  // Animasi gulir digambar DI FRAME YANG SAMA dengan langkah Lenis (di dalam rAF-nya). Lewat event scroll
  // window, transform adegan baru menyusul satu frame sesudah halaman bergeser = adegan bergetar/patah saat digulir.
  lenis.on('scroll', () => { aturGulirY(lenis.scroll); if (!reduce) semuaFrame(); });
  // dipakai penanda gulir tinta (gulir-tinta.ts) untuk seret/klik jalur
  (window as unknown as { __lenis: Lenis }).__lenis = lenis;
  const putar = (t: number): void => { lenis.raf(t); requestAnimationFrame(putar); };
  requestAnimationFrame(putar);
}
// Komponen kecil di panel: langsung muncul (berurutan) begitu terlihat di layar, lalu diam; bunyi sekali per kemunculan.
// Tampil saat >= 15% terlihat; disembunyikan lagi HANYA kalau sudah keluar seluruhnya lewat BAWAH layar (digulir
// balik ke atas titik masuknya). Keluar lewat atas = sudah dibaca, tetap tampil: dulu ikut memudar setengah
// transparan di tepi atas dan berkedip-kedip saat parallax mouse menggesernya bolak-balik melewati ambang.
panel.forEach((a, i) => a.m.forEach((m, j) => {
  m.el.style.setProperty('--jeda', `${(j * 0.1).toFixed(2)}s`);
  new IntersectionObserver((es) => es.forEach((e) => {
    if (e.intersectionRatio >= 0.15) picu(m.el, true, `p${i}-${j}`, m.sfx);
    else if (!e.isIntersecting && e.boundingClientRect.top > 0) picu(m.el, false, `p${i}-${j}`, m.sfx);
  }), { threshold: [0, 0.15] }).observe(m.el);
}));
const awanGL = hidupkanAwanGL();
hidupkanSemua();
hidupkanBingkaiTinta();
hidupkanLangitKuas();
hidupkanAnginKanvas();
hidupkanTintaNaik();
hidupkanAulaGL();
hidupkanAkhir();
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
  document.querySelectorAll('.masuk-css, [data-masuk]').forEach((el) => el.classList.add('tampil'));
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

// Gambar adegan di-decode SINKRON saat petaknya digambar. Dengan decoding async/auto Chrome boleh menampilkan petak
// TANPA gambarnya dulu lalu menyusulkannya (checker-imaging): saat digulir cepat gambar yang sudah dibuang dari cache
// decode tampak kosong sesaat walau layar muat sudah 100%. Sinkron = petak baru tampil kalau gambarnya sudah ada.
document.querySelectorAll<HTMLImageElement>('main img').forEach((img) => { img.decoding = 'sync'; });

// Gambar/video adegan bertanda .muat disembunyikan sampai selesai dimuat (atribut onload/onloadeddata di HTML,
// jalan sebelum skrip ini termuat). Di sini hanya menyapu yang sudah selesai sebelum handler terpasang.
document.querySelectorAll<HTMLImageElement | HTMLVideoElement>('.muat').forEach((el) => {
  if (el instanceof HTMLImageElement ? el.complete && el.naturalWidth > 0 : el.readyState >= 2) el.classList.remove('muat');
});
