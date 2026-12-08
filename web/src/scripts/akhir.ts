// Bagian akhir beranda (Akhir.astro):
//  - kaca pembesar di poster: hanyut dari bawah ke atas poster saat digulir + ikut mouse; lensanya memperbesar
//    salinan teks poster (transform saja, ditulis hanya saat poster terlihat dan nilainya berubah)
//  - vonis: label samping mengganti vonis (Aman / Hati-hati / Bahaya), cap menekan, jejak tinta berganti warna
import { t } from './bahasa';
import { gulirY } from './gulir-y';
const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;

function kacaPembesar(): void {
  const poster = document.querySelector<HTMLElement>('.ak-poster');
  const kaca = poster?.querySelector<HTMLElement>('.ak-kaca');
  const lensa = kaca?.querySelector<HTMLElement>('.ak-lensa');
  const isi = lensa?.querySelector<HTMLElement>('.ak-lensa-isi');
  if (!poster || !kaca || !lensa || !isi) return;
  const SKALA = 1.55;
  // geometri di-cache, diukur ulang saat ukuran berubah
  let W = 1, H = 1, lx = 0, ly = 0, R = 1, atas = 0;
  const ukur = (): void => {
    W = poster.offsetWidth; H = poster.offsetHeight;
    lx = lensa.offsetLeft; ly = lensa.offsetTop; R = lensa.offsetWidth / 2;
    atas = poster.getBoundingClientRect().top + scrollY;
    isi.style.width = `${W}px`; isi.style.height = `${H}px`;
    lalu = '';
  };
  let mx = 0, my = 0, tx = 0, ty = 0, lalu = '', tampak = false, antre = false;
  const gambar = (): void => {
    antre = false;
    if (!tampak) return;
    mx += (tx - mx) * 0.1; my += (ty - my) * 0.1;
    // kemajuan poster melintasi layar: 0 = atas poster di dasar layar, 1 = dasar poster di puncak layar
    const p = Math.min(1, Math.max(0, (gulirY() + innerHeight - atas) / (H + innerHeight)));
    // pusat lensa dalam koordinat poster: turun dari 78% ke 22% tinggi poster (kaca terasa ditarik ke atas teks)
    const cx = W * 0.5 + mx * W * 0.16;
    const cy = H * (0.78 - 0.56 * p) + my * H * 0.05;
    const kx = cx - lx - R, ky = cy - ly - R;
    const v = `${kx.toFixed(1)},${ky.toFixed(1)}`;
    if (v !== lalu) {
      lalu = v;
      kaca.style.transform = `translate(${kx.toFixed(1)}px,${ky.toFixed(1)}px)`;
      // titik poster p -> R + s(p - c) di dalam lensa
      isi.style.transform = `translate(${(R - SKALA * cx).toFixed(1)}px,${(R - SKALA * cy).toFixed(1)}px) scale(${SKALA})`;
    }
    if (Math.abs(tx - mx) + Math.abs(ty - my) > 0.002) minta();
  };
  const minta = (): void => { if (!antre) { antre = true; requestAnimationFrame(gambar); } };
  new ResizeObserver(() => { ukur(); minta(); }).observe(poster);
  addEventListener('resize', () => { ukur(); minta(); });
  new IntersectionObserver(([e]) => { tampak = !!e?.isIntersecting; if (tampak) { ukur(); minta(); } }, { rootMargin: '100px 0px' }).observe(poster);
  addEventListener('scroll', minta, { passive: true });
  if (matchMedia('(pointer: fine)').matches && !reduce) {
    addEventListener('pointermove', (e) => { if (!tampak) return; tx = (e.clientX / innerWidth) * 2 - 1; ty = (e.clientY / innerHeight) * 2 - 1; minta(); }, { passive: true });
  }
  ukur();
}

interface Vonis { id: string; kata: string; no: string; tinta: string; ket: string }
function pilihVonis(): void {
  const akar = document.querySelector<HTMLElement>('.ak-vonis');
  const data = akar?.querySelector<HTMLScriptElement>('.ak-data');
  if (!akar || !data) return;
  const semua = JSON.parse(data.textContent ?? '[]') as Vonis[];
  const kata = akar.querySelector<HTMLElement>('.ak-kata-b')!;
  const no = akar.querySelector<HTMLElement>('.ak-no-n')!;
  const ket = akar.querySelector<HTMLElement>('.ak-ket')!;
  const jejak = akar.querySelector<HTMLElement>('.ak-jejak')!;
  const jejakK = akar.querySelector<HTMLElement>('.ak-jejak-k')!;
  const cap = akar.querySelector<HTMLElement>('.ak-cap');
  const tombol = [...akar.querySelectorAll<HTMLButtonElement>('.ak-pilih')];
  let kini = akar.dataset['vonis'] ?? 'bahaya';
  const pasang = (id: string, animasi: boolean): void => {
    const v = semua.find((x) => x.id === id); if (!v) return;
    kini = id; akar.dataset['vonis'] = id;
    const lain = semua.filter((x) => x.id !== id);
    tombol.forEach((b, i) => { const l = lain[i]!; b.dataset['ke'] = l.id; b.textContent = l.kata; b.setAttribute('aria-label', t(`Lihat vonis ${l.kata}`, `Show verdict ${l.kata}`)); });
    const isi = (): void => {
      kata.textContent = v.kata; no.textContent = v.no; ket.textContent = v.ket; jejakK.textContent = v.kata;
      jejak.style.setProperty('--tinta-v', v.tinta);
    };
    if (!animasi || reduce) { isi(); return; }
    // cap menekan (properti translate terpisah dari animasi gulir yang memakai transform)
    cap?.animate([{ translate: '0 0' }, { translate: '0 9%', offset: 0.45 }, { translate: '0 0' }], { duration: 520, easing: 'cubic-bezier(.3,0,.3,1)' });
    kata.classList.add('ganti');
    setTimeout(() => {
      isi();
      kata.classList.remove('ganti');
      jejak.classList.remove('cap'); void jejak.offsetWidth; jejak.classList.add('cap');
      dispatchEvent(new CustomEvent('cek:sfx', { detail: 'thud' }));
    }, 230);
  };
  tombol.forEach((b) => b.addEventListener('click', () => { const id = b.dataset['ke']; if (id && id !== kini) pasang(id, true); }));
  pasang(kini, false);
}

export function hidupkanAkhir(): void {
  kacaPembesar();
  pilihVonis();
}
