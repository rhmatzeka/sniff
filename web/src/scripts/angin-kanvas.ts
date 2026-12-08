// Angin + debu di kanvas 2D (pengganti animasi SVG yang menggambar ulang lapisan besar tiap frame):
// potongan garis tiup meluncur sepanjang lengkungnya ke kiri, butir debu terbang ke kiri sambil bergelombang.
// Koordinat data = viewBox (w x h, preserveAspectRatio none -> skala x dan y terpisah). Resolusi dibatasi,
// hanya jalan saat terlihat, reduced-motion: tidak digambar.
import type { AnginData } from '../data/tinta';
import { sedangGulir } from './gulir-aktif';

function pasang(kv: HTMLCanvasElement): void {
  const ctx = kv.getContext('2d')!;
  const d = JSON.parse(kv.dataset['angin']!) as AnginData;
  const VW = Number(kv.dataset['w'] ?? 1600), VH = Number(kv.dataset['h'] ?? 900);
  // panjang kumulatif tiap polyline, untuk memotong segmen 26% yang meluncur
  const garis = d.garis.map((g) => {
    const p = g.slice(4) as number[];
    const cum = [0];
    for (let i = 2; i < p.length; i += 2) cum.push(cum[cum.length - 1]! + Math.hypot(p[i]! - p[i - 2]!, p[i + 1]! - p[i - 1]!));
    return { warna: g[0] as string, tebal: g[1] as number, dur: g[2] as number, jeda: g[3] as number, p, cum, L: cum[cum.length - 1]! };
  });
  let W = 1, H = 1, sx = 1, sy = 1;
  const ukur = (): void => {
    const r = kv.getBoundingClientRect();
    const q = Math.min(devicePixelRatio || 1, r.width > 1000 ? 0.75 : 1.25);
    W = Math.max(1, Math.round(r.width * q)); H = Math.max(1, Math.round(r.height * q));
    kv.width = W; kv.height = H; sx = W / VW; sy = H / VH;
  };
  const titik = (g: (typeof garis)[number], s: number): [number, number] => {
    let i = 1; while (i < g.cum.length - 1 && g.cum[i]! < s) i++;
    const a = g.cum[i - 1]!, b = g.cum[i]!, u = b > a ? (s - a) / (b - a) : 0;
    return [g.p[(i - 1) * 2]! + (g.p[i * 2]! - g.p[(i - 1) * 2]!) * u, g.p[(i - 1) * 2 + 1]! + (g.p[i * 2 + 1]! - g.p[(i - 1) * 2 + 1]!) * u];
  };
  const gambar = (t: number): void => {
    ctx.clearRect(0, 0, W, H);
    ctx.lineCap = 'round'; ctx.lineJoin = 'round';
    for (const g of garis) {
      // sama dengan CSS lama: dasharray 26/100, dashoffset 26 -> -100 linear
      let u = ((t - g.jeda) / g.dur) % 1; if (u < 0) u += 1;
      const off = 26 - 126 * u, s0 = Math.max(0, -off), s1 = Math.min(100, 26 - off);
      if (s1 <= s0) continue;
      const a = (s0 / 100) * g.L, b = (s1 / 100) * g.L;
      ctx.beginPath();
      let [x, y] = titik(g, a); ctx.moveTo(x * sx, y * sy);
      for (let i = 1; i < g.cum.length; i++) if (g.cum[i]! > a && g.cum[i]! < b) ctx.lineTo(g.p[i * 2]! * sx, g.p[i * 2 + 1]! * sy);
      [x, y] = titik(g, b); ctx.lineTo(x * sx, y * sy);
      ctx.strokeStyle = g.warna; ctx.globalAlpha = g.warna.startsWith('#e') ? 0.85 : 0.75;
      ctx.lineWidth = g.tebal * Math.min(sx, sy) * 1.1;
      ctx.stroke();
    }
    for (const [x, y, r, dur, jeda, dy, wi] of d.butir as [number, number, number, number, number, number, number][]) {
      let u = ((t - jeda) / dur) % 1; if (u < 0) u += 1;
      const op = u < 0.12 ? (u / 0.12) * 0.85 : u < 0.88 ? 0.85 - (0.15 * (u - 0.12)) / 0.76 : 0.7 * (1 - (u - 0.88) / 0.12);
      const gx = -840 * u, gy = dy * Math.sin(Math.PI * u);
      ctx.globalAlpha = op; ctx.fillStyle = d.warnaButir[wi]!;
      ctx.beginPath(); ctx.ellipse((x + gx) * sx, (y + gy) * sy, Math.max(0.6, r * sx), Math.max(0.6, r * sy), 0, 0, Math.PI * 2); ctx.fill();
    }
    ctx.globalAlpha = 1;
  };
  ukur();
  new ResizeObserver(() => { ukur(); gambar(performance.now() / 1000); }).observe(kv);
  // 30 fps: garis angin dan debu bergerak di dalam panel (tidak terikat gulir), separuh beban GPU tanpa terlihat beda
  // (layar sentuh 20 fps: GPU HP lemah)
  const JEDA = matchMedia('(pointer: coarse)').matches ? 49 : 32;
  let tampak = false, jalan = false, lalu = 0;
  const frame = (ms: number): void => {
    if (!tampak || document.hidden) { jalan = false; return; }
    if (!sedangGulir() && ms - lalu > JEDA) { lalu = ms; gambar(ms / 1000); }
    requestAnimationFrame(frame);
  };
  const mulai = (): void => { if (!jalan && tampak && !document.hidden) { jalan = true; requestAnimationFrame(frame); } };
  new IntersectionObserver((es) => { tampak = es[0]!.isIntersecting; mulai(); }).observe(kv);
  document.addEventListener('visibilitychange', mulai);
}

export function hidupkanAnginKanvas(): void {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  document.querySelectorAll<HTMLCanvasElement>('canvas[data-angin]').forEach(pasang);
}
