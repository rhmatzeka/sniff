// Layar muat beranda: angka 0-100 mengikuti aset yang BENAR-BENAR selesai (gambar dimuat + di-decode, video
// cukup data untuk diputar sampai habis, font siap). Aset yang biasanya baru dimuat saat digulir (loading="lazy",
// video preload="none", gambar efek WebGL) dipaksa dimuat sekarang, jadi saat digulir cepat tidak ada panel kosong.
// Selama memuat, gulir (roda, sentuh, tombol) ditahan; di 100 layar tersibak ke atas lalu dibuang.
// Tanpa JS kelas .memuat tidak pernah dipasang, jadi layar ini tidak tampil sama sekali.
const html = document.documentElement;
const layar = document.querySelector<HTMLElement>('.pemuat');
if (html.classList.contains('memuat') && layar) jalankan(layar);

function jalankan(layar: HTMLElement): void {
  const angka = layar.querySelector<HTMLElement>('.pm-n');
  const garis = layar.querySelector<HTMLElement>('.pm-garis i');
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;

  // ---- tahan gulir selama memuat (capture di window: jalan sebelum Lenis dan gulir bawaan) ----
  const tahan = (e: Event): void => { e.preventDefault(); e.stopImmediatePropagation(); };
  const TOMBOL = new Set([' ', 'PageDown', 'PageUp', 'ArrowDown', 'ArrowUp', 'Home', 'End']);
  const tahanTombol = (e: KeyboardEvent): void => { if (TOMBOL.has(e.key)) tahan(e); };
  const opsi = { capture: true, passive: false } as const;
  addEventListener('wheel', tahan, opsi);
  addEventListener('touchmove', tahan, opsi);
  addEventListener('keydown', tahanTombol, opsi);
  const lepas = (): void => {
    removeEventListener('wheel', tahan, opsi);
    removeEventListener('touchmove', tahan, opsi);
    removeEventListener('keydown', tahanTombol, opsi);
  };

  // ---- kumpulkan tugas muat ----
  let total = 0, selesai = 0;
  const tugas: Promise<void>[] = [];
  const tambah = (p: Promise<unknown>): void => {
    total++;
    tugas.push(p.then(() => undefined, () => undefined).finally(() => { selesai++; }));
  };
  const sudah = new Set<string>();
  /** cors: gambar mask CSS diambil browser dalam mode CORS, jadi dimuat dengan mode yang sama supaya cache terpakai */
  const gambarUrl = (url: string, cors = false): void => {
    const abs = new URL(url, location.href).href;
    const kunci = (cors ? 'c:' : '') + abs;
    if (sudah.has(kunci)) return;
    sudah.add(kunci);
    const im = new Image();
    if (cors) im.crossOrigin = 'anonymous';
    im.decoding = 'async';
    im.src = abs;
    tambah(im.decode());
  };

  // 1) semua <img>: yang lazy dipaksa dimuat sekarang, lalu tunggu selesai di-decode (siap digambar)
  document.querySelectorAll<HTMLImageElement>('img').forEach((img) => {
    if (img.loading === 'lazy') img.loading = 'eager';
    tambah(img.decode());
  });

  // 2) video: muat penuh (preload auto) lalu tunggu cukup data untuk diputar tanpa tersendat
  document.querySelectorAll<HTMLVideoElement>('video').forEach((v) => {
    if (v.readyState >= 4) return;
    tambah(new Promise<void>((beres) => {
      let cadangan = 0;
      const akhiri = (): void => { clearTimeout(cadangan); beres(); };
      v.addEventListener('canplaythrough', akhiri, { once: true });
      v.addEventListener('error', akhiri, { once: true });
      // hemat data (Data Saver) bisa mengabaikan preload: frame pertama + 5 dtk sudah cukup
      v.addEventListener('loadeddata', () => { cadangan = window.setTimeout(akhiri, 5000); }, { once: true });
      if (v.preload !== 'auto') { v.preload = 'auto'; if (v.readyState < 2) v.load(); }
    }));
    // poster tampil sebelum frame pertama
    if (v.poster) gambarUrl(v.poster);
  });

  // 3) gambar efek WebGL (canvas[data-gerak], motion.ts memuatnya langsung juga: satu unduhan, cache bersama)
  document.querySelectorAll<HTMLCanvasElement>('canvas[data-gerak]').forEach((c) => {
    try { const g = JSON.parse(c.dataset['gerak'] ?? '{}') as { gambar?: string }; if (g.gambar) gambarUrl(g.gambar); } catch { /* abaikan */ }
  });

  // 4) gambar dari CSS (mask, latar) di aturan yang berlaku untuk layar ini + style inline
  const URL_CSS = /url\(\s*["']?([^"')]+?\.(?:webp|png|jpe?g|avif|gif|svg))["']?\s*\)/gi;
  const pindai = (teks: string, cors = false): void => { for (const m of teks.matchAll(URL_CSS)) if (m[1] && !m[1].startsWith('data:')) gambarUrl(m[1], cors); };
  const telusuri = (aturan: CSSRuleList): void => {
    for (const r of Array.from(aturan)) {
      if (r instanceof CSSMediaRule) { if (matchMedia(r.conditionText).matches) telusuri(r.cssRules); }
      else if (r instanceof CSSSupportsRule) { if (CSS.supports(r.conditionText)) telusuri(r.cssRules); }
      else if (r instanceof CSSStyleRule && r.cssText.includes('url(')) pindai(r.cssText, /\bmask/.test(r.cssText));
    }
  };
  for (const s of Array.from(document.styleSheets)) { try { telusuri(s.cssRules); } catch { /* lembar gaya lintas domain */ } }
  document.querySelectorAll<HTMLElement>('[style*="url("]').forEach((el) => pindai(el.getAttribute('style') ?? ''));

  // 5) font
  tambah(document.fonts.ready);

  // ---- angka berjalan mulus menuju persentase nyata (tidak pernah mundur, tertahan di 99 sampai semua beres) ----
  let tampil = 0, semua = false, akhir = 0;
  const t0 = performance.now();
  const BATAS = 30000;   // pengaman: jaringan macet / aset rusak tidak boleh mengunci halaman selamanya
  const frame = (now: number): void => {
    const nyata = total ? (selesai / total) * 100 : 100;
    const target = semua ? 100 : Math.min(99, nyata);
    // cepat mengejar, tapi tiap frame paling sedikit naik sedikit supaya angkanya terasa hidup
    if (tampil < target) tampil = Math.min(target, tampil + Math.max((target - tampil) * (semua ? 0.2 : 0.09), 0.25));
    const n = Math.floor(tampil);
    if (angka && angka.textContent !== String(n)) { angka.textContent = String(n); layar.setAttribute('aria-valuenow', String(n)); }
    garis?.style.setProperty('--p', (tampil / 100).toFixed(4));
    if (semua && tampil >= 100) {
      if (!akhir) akhir = now;
      if (now - akhir > 260) { buka(); return; }
    }
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);

  const beres = (): void => {
    if (semua) return;
    // dua frame: semua yang baru di-decode sempat tergambar di balik layar muat
    requestAnimationFrame(() => requestAnimationFrame(() => { semua = true; }));
  };
  Promise.all(tugas).then(beres);
  setTimeout(beres, Math.max(0, BATAS - (performance.now() - t0)));

  // ---- tersibak ke atas lalu dibuang ----
  function buka(): void {
    lepas();
    layar.classList.add('pergi');
    html.classList.remove('memuat');
    dispatchEvent(new CustomEvent('cek:siap'));
    const buang = (): void => layar.remove();
    if (reduce) setTimeout(buang, 350);
    else layar.addEventListener('transitionend', buang, { once: true });
    setTimeout(buang, 1500);
  }
}
