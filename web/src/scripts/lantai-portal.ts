// Lantai portal hidup (meniru referensi): bidang pucat dengan garis tipis + gugusan arsir hitam tebal yang memusat
// ke kaki portal dan terus mengalir pelan ke samping seperti pasir tertiup angin. Titik hilang ikut pointer
// (mouse) sehingga lantai terasa berputar 3D bersama lapisan lain. Kanvas setengah resolusi, jalan hanya saat
// terlihat; reduced-motion: satu gambar diam.

let S = 31;
const acak = (): number => { S = (S * 1664525 + 1013904223) >>> 0; return S / 4294967296; };

interface Gugus { u: number; lebar: number; t0: number; t1: number; n: number; laju: number; fase: number }

function pasang(kv: HTMLCanvasElement): void {
  const ctx = kv.getContext('2d')!;
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const gugus: Gugus[] = Array.from({ length: 9 }, () => ({
    u: acak() * 1.4 - 0.2, lebar: 0.08 + acak() * 0.16, t0: 0.42 + acak() * 0.25, t1: 0.92 + acak() * 0.12,
    n: 7 + Math.floor(acak() * 9), laju: (acak() < 0.5 ? -1 : 1) * (0.006 + acak() * 0.012), fase: acak() * 6.3,
  }));
  const tipis = Array.from({ length: 22 }, () => [acak(), 0.08 + Math.pow(acak(), 1.4) * 0.6, 0.04 + acak() * 0.22]);
  let W = 1, H = 1, px = 0, tpx = 0;
  const ukur = (): void => {
    const r = kv.getBoundingClientRect();
    const q = Math.min(devicePixelRatio || 1, r.width > 900 ? 0.6 : 1);
    W = Math.max(1, Math.round(r.width * q)); H = Math.max(1, Math.round(r.height * q));
    kv.width = W; kv.height = H;
  };
  const gambar = (t: number): void => {
    px += (tpx - px) * 0.08;
    const vx = W * (0.5 - px * 0.12), vy = -H * 0.02;
    ctx.fillStyle = '#ebe8df'; ctx.fillRect(0, 0, W, H);
    ctx.lineCap = 'round'; ctx.strokeStyle = '#161616';
    // garis tipis melintang (papan lantai jauh)
    for (const [x, y, pj] of tipis) {
      const yy = y! * H, xx = vx + (x! - 0.5) * W * (0.4 + y! * 1.4);
      ctx.globalAlpha = 0.45; ctx.lineWidth = Math.max(1, (0.6 + y! * 2) * W / 900);
      ctx.beginPath(); ctx.moveTo(xx, yy); ctx.lineTo(xx + pj! * W * (0.3 + y!), yy); ctx.stroke();
    }
    // gugusan arsir memusat yang mengalir
    for (const g of gugus) {
      let u = g.u + g.laju * t; u = ((u + 0.3) % 1.6 + 1.6) % 1.6 - 0.3;
      const kedip = 0.75 + 0.25 * Math.sin(t * 0.9 + g.fase);
      for (let i = 0; i < g.n; i++) {
        const uu = u + (i / g.n - 0.5) * g.lebar;
        const x0 = vx + (uu - 0.5) * W * 2.4, y0 = H * 1.02;
        const a = g.t0 + (i % 3) * 0.03, b = Math.min(1.05, g.t1);
        const xa = x0 + (vx - x0) * (1 - a), ya = vy + (y0 - vy) * a;
        const xb = x0 + (vx - x0) * (1 - b), yb = vy + (y0 - vy) * b;
        ctx.globalAlpha = 0.9 * kedip;
        ctx.lineWidth = Math.max(1, (2.5 + (1 - Math.abs(uu - 0.5)) * 5) * W / 900 * (0.6 + a));
        ctx.beginPath(); ctx.moveTo(xa, ya); ctx.lineTo(xb, yb); ctx.stroke();
      }
    }
    // goresan pendek di sekitar kaki portal
    ctx.globalAlpha = 0.7;
    for (let i = 0; i < 6; i++) {
      const x = vx + Math.sin(i * 2.1 + t * 0.4) * W * 0.06, y = H * (0.08 + i * 0.05);
      ctx.lineWidth = Math.max(1, 2 * W / 900);
      ctx.beginPath(); ctx.moveTo(x, y); ctx.lineTo(x + (x - vx) * 0.3, y + H * 0.04); ctx.stroke();
    }
    ctx.globalAlpha = 1;
  };
  ukur();
  new ResizeObserver(() => { ukur(); gambar(performance.now() / 1000); }).observe(kv);
  if (reduce) { gambar(3); return; }
  if (matchMedia('(pointer: fine)').matches) addEventListener('pointermove', (e) => { tpx = (e.clientX / innerWidth) * 2 - 1; }, { passive: true });
  let tampak = false, jalan = false, lalu = 0;
  const frame = (ms: number): void => {
    if (!tampak || document.hidden) { jalan = false; return; }
    if (ms - lalu > 32) { lalu = ms; gambar(ms / 1000); }
    requestAnimationFrame(frame);
  };
  const mulai = (): void => { if (!jalan && tampak && !document.hidden) { jalan = true; requestAnimationFrame(frame); } };
  new IntersectionObserver((es) => { tampak = es[0]!.isIntersecting; mulai(); }).observe(kv);
  document.addEventListener('visibilitychange', mulai);
  gambar(0);
}

export function hidupkanLantaiPortal(): void {
  document.querySelectorAll<HTMLCanvasElement>('canvas.po-lantai').forEach(pasang);
}
