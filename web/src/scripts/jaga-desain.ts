// Penghalang ringan penyalinan desain: klik kanan, seret, dan simpan gambar/video/kanvas dimatikan.
// Teks tetap bisa dipilih. Ini bukan jaminan (screenshot tetap bisa); penjaga utama ada di server.
const ASET = 'img, video, canvas, picture, svg';
const kena = (t: EventTarget | null): boolean => t instanceof Element && t.closest(ASET) !== null;
document.addEventListener('contextmenu', (e) => {
  if (kena(e.target)) e.preventDefault();
});
document.addEventListener('dragstart', (e) => {
  if (kena(e.target)) e.preventDefault();
});
console.log(
  '%cBerhenti.%c\nDesain, ilustrasi, dan animasi Cek Agent dilindungi hak cipta. Dilarang menyalin, menjiplak, atau memakainya untuk melatih AI.',
  'font:700 28px serif;color:#9E1B1B',
  'font:14px sans-serif',
);
