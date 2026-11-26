// Efek pointer gaya referensi (santionispirits), hanya untuk pointer halus (mouse) dan tanpa reduced-motion:
// 1) Jejak tinta: kanvas layar penuh (mix-blend-mode multiply) yang dicap kuas abu-abu kering sepanjang gerak
//    pointer lalu memudar ~1 dtk. Di area terang (huruf judul, awan, kertas) jadi noda tinta; di area gelap
//    nyaris tak terlihat.
// 2) Bingkai tinta: garis tepi panel BESAR ([data-bingkai]) digambar ulang sebagai goresan tinta yang tebalnya
//    sedikit tak rata, lalu menebal + menggumpal ke luar dan bergolak di dekat pointer. Panel kecil (inset,
//    kotak cerita, balon) sengaja tidak diberi atribut ini.
// Tanpa mouse, bingkai tetap digambar (diam) supaya tampilannya sama.

const klem = (v: number, a = 0, b = 1): number => Math.min(b, Math.max(a, v));
const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
const halus = matchMedia('(pointer: fine)').matches && !reduce;
const NS = 'http://www.w3.org/2000/svg';
const TINTA = '#161616';

// ---------- pointer bersama ----------
let px = -1e4, py = -1e4, adaPointer = false;

// ---------- 1) jejak tinta ----------
function jejak(): (x: number, y: number) => void {
  const kv = document.createElement('canvas');
  kv.className = 'jejak-tinta';
  kv.setAttribute('aria-hidden', 'true');
  document.body.append(kv);
  const ctx = kv.getContext('2d')!;
  const SK = 0.5; // setengah resolusi: noda memang lembut, jauh lebih ringan
  const ukur = (): void => { kv.width = Math.ceil(innerWidth * SK); kv.height = Math.ceil(innerHeight * SK); };
  ukur(); addEventListener('resize', ukur);
  // cap kuas kering: elips lembut berlubang-lubang + serat memanjang
  const cap = document.createElement('canvas'); cap.width = 96; cap.height = 48;
  const c = cap.getContext('2d')!;
  const g = c.createRadialGradient(48, 24, 2, 48, 24, 46);
  g.addColorStop(0, 'rgba(105,103,99,0.95)'); g.addColorStop(0.55, 'rgba(120,118,114,0.6)'); g.addColorStop(1, 'rgba(140,138,134,0)');
  c.save(); c.scale(1, 0.5); c.fillStyle = g; c.beginPath(); c.arc(48, 48, 46, 0, Math.PI * 2); c.fill(); c.restore();
  let s = 9;
  const acak = (): number => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; };
  c.globalCompositeOperation = 'destination-out';
  for (let i = 0; i < 70; i++) { c.globalAlpha = 0.4 + acak() * 0.6; c.beginPath(); c.arc(acak() * 96, acak() * 48, 0.6 + acak() * 2.4, 0, Math.PI * 2); c.fill(); }
  for (let i = 0; i < 6; i++) { c.globalAlpha = 0.5; c.fillRect(0, 6 + acak() * 36, 96, 0.8 + acak()); }
  let lx = 0, ly = 0, ada = false, sisa = 0, jalan = false;
  const frame = (): void => {
    ctx.globalCompositeOperation = 'destination-out';
    ctx.fillStyle = 'rgba(0,0,0,0.07)';
    ctx.fillRect(0, 0, kv.width, kv.height);
    if (--sisa > 0) requestAnimationFrame(frame);
    else { ctx.clearRect(0, 0, kv.width, kv.height); jalan = false; }
  };
  return (x: number, y: number): void => {
    if (!ada) { lx = x; ly = y; ada = true; }
    const dx = x - lx, dy = y - ly, d = Math.hypot(dx, dy);
    if (d < 2) return;
    const sudut = Math.atan2(dy, dx), besar = klem(0.55 + d / 60, 0.55, 1.4);
    ctx.globalCompositeOperation = 'source-over';
    for (let t = 0; t <= d; t += 7) {
      const x0 = (lx + (dx * t) / d) * SK, y0 = (ly + (dy * t) / d) * SK;
      ctx.save(); ctx.translate(x0, y0); ctx.rotate(sudut); ctx.scale(besar * SK * 1.2, besar * SK * 1.2);
      ctx.globalAlpha = 0.62; ctx.drawImage(cap, -48, -24); ctx.restore();
    }
    lx = x; ly = y;
    sisa = 90;
    if (!jalan) { jalan = true; requestAnimationFrame(frame); }
  };
}

// ---------- 2) bingkai tinta ----------
interface Bingkai { el: HTMLElement; svg: SVGSVGElement; jalur: SVGPathElement; titik: [number, number][]; w: number; h: number; kuat: number; benih: number; tampak: boolean }
const semua: Bingkai[] = [];

/** data-bingkai = titik sudut pecahan "x,y x,y ..." searah jarum jam (default persegi). */
function bentuk(el: HTMLElement): [number, number][] {
  const d = el.dataset['bingkai'];
  if (!d) return [[0, 0], [1, 0], [1, 1], [0, 1]];
  return d.trim().split(/\s+/).map((p) => p.split(',').map(Number) as [number, number]);
}

function gambar(b: Bingkai, waktu: number, lokal: [number, number] | null): void {
  const { w, h } = b;
  const tebal = 3.6, gumpal = 16 * b.kuat, sigma = 78;
  let d = '';
  const n = b.titik.length;
  for (let i = 0; i < n; i++) {
    const [ax, ay] = b.titik[i]!, [bx, by] = b.titik[(i + 1) % n]!;
    const x0 = ax * w, y0 = ay * h, x1 = bx * w, y1 = by * h;
    const L = Math.hypot(x1 - x0, y1 - y0);
    if (L < 1) continue;
    const ux = (x1 - x0) / L, uy = (y1 - y0) / L, nx = uy, ny = -ux; // normal ke luar (searah jarum jam, y ke bawah)
    const luar: string[] = [], dalam: string[] = [];
    const langkah = Math.max(6, L / 160);
    // diperpanjang setengah tebal di kedua ujung supaya sudut tertutup rapat
    for (let s = -tebal; s <= L + tebal + 0.01; s += langkah) {
      const ss = Math.min(s, L + tebal);
      const x = x0 + ux * ss, y = y0 + uy * ss;
      const g = (ss + i * 997 + b.benih);
      let t = tebal * (1 + 0.22 * Math.sin(g * 0.031) + 0.14 * Math.sin(g * 0.117 + 1.3));
      let keluar = 0;
      if (lokal && gumpal > 0.05) {
        const dist = Math.hypot(x - lokal[0], y - lokal[1]);
        const k = Math.exp(-(dist * dist) / (sigma * sigma));
        if (k > 0.002) {
          const golak = 0.65 + 0.35 * Math.sin(g * 0.09 + waktu * 4.2) + 0.2 * Math.sin(g * 0.23 - waktu * 6.1);
          t += gumpal * k * golak;
          keluar = gumpal * 0.55 * k * golak;
        }
      }
      luar.push(`${(x + nx * (t / 2 + keluar)).toFixed(1)} ${(y + ny * (t / 2 + keluar)).toFixed(1)}`);
      dalam.push(`${(x - nx * (t / 2)).toFixed(1)} ${(y - ny * (t / 2)).toFixed(1)}`);
    }
    d += `M${luar.join('L')}L${dalam.reverse().join('L')}Z`;
  }
  b.jalur.setAttribute('d', d);
}

function pasang(el: HTMLElement): Bingkai {
  const svg = document.createElementNS(NS, 'svg');
  svg.classList.add('bingkai-tinta');
  svg.setAttribute('aria-hidden', 'true');
  const jalur = document.createElementNS(NS, 'path');
  jalur.setAttribute('fill', TINTA);
  svg.append(jalur);
  el.append(svg);
  el.classList.add('berbingkai');
  const b: Bingkai = { el, svg, jalur, titik: bentuk(el), w: 0, h: 0, kuat: 0, benih: semua.length * 131, tampak: false };
  const ukur = (): void => {
    b.w = el.offsetWidth; b.h = el.offsetHeight;
    svg.setAttribute('viewBox', `-24 -24 ${b.w + 48} ${b.h + 48}`);
    gambar(b, performance.now() / 1000, null);
  };
  new ResizeObserver(ukur).observe(el);
  new IntersectionObserver((es) => { b.tampak = es[0]!.isIntersecting; }, { rootMargin: '100px' }).observe(el);
  ukur();
  return b;
}

let jalanB = false;
function frameBingkai(): void {
  const waktu = performance.now() / 1000;
  let aktif = false;
  for (const b of semua) {
    if (!b.tampak || !b.w) continue;
    const r = b.el.getBoundingClientRect();
    const sk = r.width / b.w || 1;
    const lx = (px - r.left) / sk, ly = (py - r.top) / sk;
    // dekat garis: jarak ke kotak (di luar) atau ke tepi terdekat (di dalam) < 140 px
    const luarX = Math.max(-lx, lx - b.w, 0), luarY = Math.max(-ly, ly - b.h, 0);
    const dalamTepi = Math.min(Math.abs(lx), Math.abs(lx - b.w), Math.abs(ly), Math.abs(ly - b.h));
    const jarak = luarX || luarY ? Math.hypot(luarX, luarY) : dalamTepi;
    const target = adaPointer && jarak < 140 ? 1 : 0;
    b.kuat += (target - b.kuat) * 0.12;
    if (b.kuat < 0.003 && target === 0) { if (b.kuat !== 0) { b.kuat = 0; gambar(b, waktu, null); } continue; }
    aktif = true;
    gambar(b, waktu, [lx, ly]);
  }
  if (aktif) requestAnimationFrame(frameBingkai); else jalanB = false;
}

export function hidupkanBingkaiTinta(): void {
  document.querySelectorAll<HTMLElement>('[data-bingkai]').forEach((el) => semua.push(pasang(el)));
  document.documentElement.classList.add('bingkai-js');
  if (!halus) return;
  const cap = jejak();
  addEventListener('pointermove', (e) => {
    if (e.pointerType !== 'mouse') return;
    px = e.clientX; py = e.clientY; adaPointer = true;
    cap(px, py);
    if (!jalanB) { jalanB = true; requestAnimationFrame(frameBingkai); }
  }, { passive: true });
  document.documentElement.addEventListener('pointerleave', () => { adaPointer = false; });
}
