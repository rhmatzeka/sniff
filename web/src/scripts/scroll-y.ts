// Posisi gulir bersama untuk semua animasi beranda. Membaca window.scrollY di dalam requestAnimationFrame sesudah
// skrip lain menulis style memaksa browser menghitung ulang gaya + layout di tengah frame (layout thrashing).
// Nilainya disimpan di sini: diperbarui di event scroll (awal frame, layout masih bersih) dan oleh Lenis
// (gulir halus roda mouse) tepat saat ia menggulir, jadi semua pembaca memakai angka yang sama dalam satu frame.
let y = typeof window === 'undefined' ? 0 : window.scrollY;
if (typeof window !== 'undefined') {
  addEventListener('scroll', () => { y = window.scrollY; }, { passive: true, capture: true });
  addEventListener('resize', () => { y = window.scrollY; });
}
export const gulirY = (): number => y;
export const aturGulirY = (v: number): void => { y = v; };
