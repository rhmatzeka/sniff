// Adegan beranda: panggung menempel (sticky) setinggi beberapa layar. Progres gulir p (0..1) menggerakkan:
//   .bingkai  : panel berbingkai kecil membesar sampai penuh layar (kamera "masuk")
//   .lensa    : dorongan pelan terus-menerus ke titik fokus ilustrasi
//   [data-masuk="a"] : elemen meluncur masuk mulai p=a dari arah data-dari (kiri|kanan|bawah|atas|cap)
// Event `cek:scene` (nomor data-bab) dikirim ke musik saat adegan berganti; `cek:sfx` untuk cap.
import { hidupkanSemua } from './gerak';

interface Masuk { el: HTMLElement; a: number; dari: string; sfx: string; bunyi: boolean }
interface Adg { el: HTMLElement; bab: number; bingkai: HTMLElement | null; lensa: HTMLElement | null; awal: number; zoom: number; masuk: Masuk[] }

const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
const clamp = (v: number, a = 0, b = 1): number => Math.min(b, Math.max(a, v));
const seg = (p: number, a: number, b: number): number => clamp((p - a) / (b - a));
const ease = (t: number): number => 1 - Math.pow(1 - t, 3);

const daftar: Adg[] = [...document.querySelectorAll<HTMLElement>('.adg')].map((el) => ({
  el,
  bab: Number(el.dataset['bab'] ?? 0),
  bingkai: el.querySelector<HTMLElement>('.bingkai'),
  lensa: el.querySelector<HTMLElement>('.lensa'),
  awal: Number(el.dataset['awal'] ?? 0.6),
  zoom: Number(el.dataset['zoom'] ?? 0.18),
  masuk: [...el.querySelectorAll<HTMLElement>('[data-masuk]')].map((m) => ({
    el: m, a: Number(m.dataset['masuk']), dari: m.dataset['dari'] ?? 'bawah', sfx: m.dataset['sfx'] ?? '', bunyi: false,
  })),
}));

const geser = (dari: string, k: number): string => {
  const s = 1 - k;
  switch (dari) {
    case 'kiri': return `translateX(${-70 * s}px) rotate(${-2 * s}deg)`;
    case 'kanan': return `translate(${80 * s}px, ${-16 * s}px) rotate(${3 * s}deg)`;
    case 'atas': return `translateY(${-50 * s}px)`;
    case 'cap': return `scale(${1 + 1.4 * s}) rotate(${-8 + 4 * s}deg)`;
    default: return `translateY(${50 * s}px)`;
  }
};

let babAktif = 0;
function frame(): void {
  let terbanyak = 0, babBaru = babAktif;
  for (const a of daftar) {
    const r = a.el.getBoundingClientRect();
    const tampak = Math.min(r.bottom, innerHeight) - Math.max(r.top, 0);
    if (tampak > terbanyak) { terbanyak = tampak; babBaru = a.bab || babBaru; }
    if (r.bottom < -innerHeight || r.top > innerHeight * 2) continue;
    const p = clamp(-r.top / Math.max(1, r.height - innerHeight));
    if (a.bingkai) {
      const k = ease(seg(p, 0, 0.28));
      a.bingkai.style.transform = `scale(${a.awal + (1 - a.awal) * k})`;
      a.bingkai.style.setProperty('--tepi', String(1 - k));
    }
    if (a.lensa) a.lensa.style.transform = `scale(${1 + a.zoom * ease(seg(p, 0.05, 1))})`;
    for (const m of a.masuk) {
      const k = ease(seg(p, m.a, m.a + 0.1));
      m.el.style.opacity = String(k);
      m.el.style.transform = geser(m.dari, k);
      if (m.sfx && k > 0.9 && !m.bunyi) { m.bunyi = true; dispatchEvent(new CustomEvent('cek:sfx', { detail: m.sfx })); }
      if (k < 0.1) m.bunyi = false;
    }
  }
  if (babBaru !== babAktif) { babAktif = babBaru; dispatchEvent(new CustomEvent('cek:scene', { detail: babAktif })); }
}

let antre = false;
const minta = (): void => { if (!antre) { antre = true; requestAnimationFrame(() => { antre = false; frame(); }); } };

hidupkanSemua();
if (reduce) {
  document.documentElement.classList.add('tenang');
} else {
  addEventListener('scroll', minta, { passive: true });
  addEventListener('resize', minta);
  frame();
}
