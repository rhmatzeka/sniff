// Layar sentuh: selama jari sedang menggulir, efek latar yang bergerak SENDIRI (kanvas tinta/awan/langit/angin/
// aula, animasi CSS berulang) berhenti sebentar supaya GPU HP penuh dipakai untuk menggulir, lalu jalan lagi
// ~0,22 dtk sesudah gulir berhenti (lanjut dari posisinya, tidak melompat). Yang digerakkan gulir (bingkai menyusut,
// panel merapat, awan naik, tinta menempel) tetap digambar. Desktop (mouse) tidak terpengaruh.
// Diuji dengan model GPU lemah: kanvas + animasi latar = hampir semua frame patah saat gulir cepat di HP.
const sentuh = typeof window !== 'undefined' && matchMedia('(pointer: coarse)').matches
  && !matchMedia('(prefers-reduced-motion: reduce)').matches
  && !new URLSearchParams(location.search).has('tanpa-jeda');   // pembanding uji
let aktif = false, pewaktu = 0;
const pendengar = new Set<(aktif: boolean) => void>();
/** true selama layar sentuh sedang digulir: lewati gambar ulang yang hanya digerakkan waktu. */
export const sedangGulir = (): boolean => aktif;
/** Dipanggil saat gulir mulai (true) dan berhenti (false). */
export const saatGulir = (f: (aktif: boolean) => void): void => { pendengar.add(f); };

if (sentuh) {
  const atur = (v: boolean): void => {
    if (aktif === v) return;
    aktif = v;
    pendengar.forEach((f) => f(v));
  };
  addEventListener('scroll', () => {
    atur(true);
    clearTimeout(pewaktu);
    pewaktu = window.setTimeout(() => atur(false), 220);
  }, { passive: true });
  // animasi CSS berbasis waktu yang sedang jalan dijeda lewat Web Animations API (tanpa hitung ulang gaya);
  // yang sudah dijeda karena bagiannya di luar layar (komik-tinta.ts) tidak ikut dijalankan lagi
  const dijeda: Animation[] = [];
  saatGulir((v) => {
    if (v) {
      for (const a of document.getAnimations()) {
        if (!(a instanceof CSSAnimation) || a.timeline !== document.timeline || a.playState !== 'running') continue;
        a.pause(); dijeda.push(a);
      }
    } else {
      for (const a of dijeda.splice(0)) if (a.playState === 'paused') a.play();
    }
  });
}
