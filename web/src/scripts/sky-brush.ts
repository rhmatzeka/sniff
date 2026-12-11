import { sedangGulir } from './scroll-active';
// Langit sapuan kuas hidup (meniru latar referensi santionispirits): sapuan kuas kering bergelombang yang naik
// miring ke kanan terus muncul, mengalir pelan searah sapuan, lalu memudar silih berganti di atas dasar arang.
// Tiap sapuan = bitmap pra-render (serat kuas + putus-putus) supaya per frame cukup drawImage, kanvas setengah
// resolusi, maks 30 fps, berhenti saat tidak terlihat atau tab disembunyikan. Parallax mouse lewat data-dalam
// pada wadahnya (comic-ink.ts). reduced-motion: satu gambar diam.

let S = 17;
const acak = (): number => { S = (S * 1664525 + 1013904223) >>> 0; return S / 4294967296; };
const SK = 0.5;

/** Bitmap satu sapuan: pita bergelombang dari banyak serat kuas, ujung meruncing, sebagian serat putus. */
function buatSapuan(terang: boolean): HTMLCanvasElement {
  const L = 520 + acak() * 520, T = 40 + acak() * 70, amp = 18 + acak() * 34, gel = 0.8 + acak() * 0.9;
  const pad = amp + T;
  const kv = document.createElement('canvas');
  kv.width = Math.ceil(L * SK); kv.height = Math.ceil((T + pad * 2) * SK);
  const c = kv.getContext('2d')!;
  c.scale(SK, SK); c.lineCap = 'round';
  const warna = terang ? [62, 61, 59] : [12, 12, 12];
  const serat = 14 + Math.floor(acak() * 16);
  const fase = acak() * Math.PI * 2;
  for (let i = 0; i < serat; i++) {
    const v = (i / (serat - 1) - 0.5) * T;             // posisi melintang
    const mulai = acak() * L * 0.22, akhir = L - acak() * L * 0.25;
    const a = (0.25 + acak() * 0.55) * (terang ? 0.85 : 0.9);
    c.strokeStyle = `rgba(${warna[0]},${warna[1]},${warna[2]},${a.toFixed(2)})`;
    c.lineWidth = 1.2 + acak() * 3.6;
    c.setLineDash([40 + acak() * 260, 6 + acak() * 40]);
    c.lineDashOffset = acak() * 200;
    c.beginPath();
    for (let x = mulai; x <= akhir; x += 12) {
      const k = x / L;
      const runcing = Math.sin(Math.PI * k) ** 0.6;      // pita menipis di kedua ujung
      const y = pad + T / 2 + Math.sin(k * Math.PI * 2 * gel + fase) * amp + v * runcing;
      if (x === mulai) c.moveTo(x, y); else c.lineTo(x, y);
    }
    c.stroke();
  }
  return kv;
}

interface Sapu { img: HTMLCanvasElement; x: number; y: number; rot: number; umur: number; hidup: number; laju: number; alfa: number }

function pasang(kv: HTMLCanvasElement): void {
  const ctx = kv.getContext('2d')!;
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const dasar = kv.dataset['dasar'] ?? '#232323';
  const banyak = Number(kv.dataset['banyak'] ?? 16);
  const pustaka = Array.from({ length: 14 }, (_, i) => buatSapuan(i % 3 !== 0));
  let W = 0, H = 0, skala = 1;
  const ukur = (): void => {
    const r = kv.getBoundingClientRect();
    W = Math.max(1, Math.ceil(r.width * SK)); H = Math.max(1, Math.ceil(r.height * SK));
    kv.width = W; kv.height = H;
    // sapuan dibuat untuk layar lebar; layar sempit (HP) memakai sapuan yang lebih kecil
    skala = Math.min(1, Math.max(0.45, W / 1000));
  };
  const baru = (t: number, acakUmur: boolean): Sapu => {
    const hidup = 3.2 + acak() * 3.6;
    return {
      img: pustaka[Math.floor(acak() * pustaka.length)]!,
      x: (acak() * 1.2 - 0.25) * W, y: (acak() * 1.1 - 0.05) * H,
      rot: -0.32 + acak() * 0.2,                         // naik miring ke kanan seperti referensi
      umur: acakUmur ? t - acak() * hidup : t, hidup, laju: (10 + acak() * 22) * SK, alfa: 0.55 + acak() * 0.45,
    };
  };
  let sapu: Sapu[] = [];
  const gambar = (t: number): void => {
    ctx.globalAlpha = 1; ctx.fillStyle = dasar; ctx.fillRect(0, 0, W, H);
    for (let i = 0; i < sapu.length; i++) {
      let s = sapu[i]!;
      let k = (t - s.umur) / s.hidup;
      if (k >= 1) { s = sapu[i] = baru(t, false); k = 0; }
      // muncul cepat, bertahan, memudar pelan
      const a = Math.min(1, k / 0.25) * Math.min(1, (1 - k) / 0.45) * s.alfa;
      const geser = (t - s.umur) * s.laju;
      ctx.save();
      ctx.translate(s.x + Math.cos(s.rot) * geser, s.y + Math.sin(s.rot) * geser);
      ctx.rotate(s.rot);
      ctx.scale(skala, skala);
      ctx.globalAlpha = a;
      ctx.drawImage(s.img, -s.img.width / 2, -s.img.height / 2);
      ctx.restore();
    }
  };
  ukur();
  sapu = Array.from({ length: banyak }, () => baru(0, true));
  new ResizeObserver(() => { ukur(); gambar(performance.now() / 1000); }).observe(kv);
  if (reduce) { gambar(2); return; }
  // 30 fps (layar sentuh 15 fps: sapuan bergerak pelan, GPU HP lemah)
  const JEDA = matchMedia('(pointer: coarse)').matches ? 66 : 32;
  let tampak = false, jalan = false, lalu = 0;
  const frame = (ms: number): void => {
    if (!tampak || document.hidden) { jalan = false; return; }
    if (!sedangGulir() && ms - lalu > JEDA) { lalu = ms; gambar(ms / 1000); }
    requestAnimationFrame(frame);
  };
  const mulai = (): void => { if (!jalan && tampak && !document.hidden) { jalan = true; requestAnimationFrame(frame); } };
  new IntersectionObserver((es) => { tampak = es[0]!.isIntersecting; mulai(); }).observe(kv);
  document.addEventListener('visibilitychange', mulai);
  gambar(0);
}

export function hidupkanLangitKuas(): void {
  document.querySelectorAll<HTMLCanvasElement>('canvas[data-langit]').forEach(pasang);
}
