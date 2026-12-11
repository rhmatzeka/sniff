// Bingkai tinta gaya referensi (santionispirits): garis tepi panel BESAR ([data-bingkai]) digambar ulang sebagai
// goresan tinta yang tebalnya sedikit tak rata, lalu menebal + menggumpal ke luar dan bergolak di dekat pointer.
// Panel kecil (inset, kotak cerita, balon) sengaja tidak diberi atribut ini. Hanya mouse dan tanpa
// reduced-motion; tanpa mouse bingkai tetap digambar (diam) supaya tampilannya sama.
// Ringan: tiap sisi = <path> sendiri dan hanya sisi yang terkena pointer yang ditulis ulang, jadi GPU hanya
// menggambar ulang jalur tipis sisi itu (dulu satu path keliling panel = seluruh panel digambar ulang tiap frame).

const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
const halus = matchMedia('(pointer: fine)').matches && !reduce;
const NS = 'http://www.w3.org/2000/svg';
const TINTA = '#161616';

// ---------- pointer bersama ----------
let px = -1e4, py = -1e4, adaPointer = false;

// ---------- 2) bingkai tinta ----------
interface Bingkai { el: HTMLElement; svg: SVGSVGElement; jalur: SVGPathElement[]; kena: boolean[]; titik: [number, number][]; w: number; h: number; kuat: number; benih: number; tampak: boolean }
const semua: Bingkai[] = [];

/** data-bingkai = titik sudut pecahan "x,y x,y ..." searah jarum jam (default persegi). */
function bentuk(el: HTMLElement): [number, number][] {
  // data-bingkai-hp: bentuk lain untuk layar sempit (mis. bingkai portal lebih lancip di HP)
  const d = (innerWidth < 700 && el.dataset['bingkaiHp']) || el.dataset['bingkai'];
  if (!d) return [[0, 0], [1, 0], [1, 1], [0, 1]];
  return d.trim().split(/\s+/).map((p) => p.split(',').map(Number) as [number, number]);
}

const SIGMA = 78, JANGKAU = SIGMA * 2.6;   // di luar ~2,6 sigma gumpalan < 0,2% (tak terlihat)

/** jarak titik ke ruas garis */
function jarakRuas(px0: number, py0: number, x0: number, y0: number, x1: number, y1: number): number {
  const dx = x1 - x0, dy = y1 - y0, L2 = dx * dx + dy * dy || 1;
  const t = Math.max(0, Math.min(1, ((px0 - x0) * dx + (py0 - y0) * dy) / L2));
  return Math.hypot(px0 - (x0 + dx * t), py0 - (y0 + dy * t));
}

/** semua = gambar ulang semua sisi (ukuran berubah); selain itu hanya sisi yang terkena pointer (atau baru lepas). */
function gambar(b: Bingkai, waktu: number, lokal: [number, number] | null, semua = false): void {
  const { w, h } = b;
  const tebal = 3.6, gumpal = 16 * b.kuat, sigma = SIGMA;
  const n = b.titik.length;
  for (let i = 0; i < n; i++) {
    const [ax, ay] = b.titik[i]!, [bx, by] = b.titik[(i + 1) % n]!;
    const x0 = ax * w, y0 = ay * h, x1 = bx * w, y1 = by * h;
    const L = Math.hypot(x1 - x0, y1 - y0);
    if (L < 1) continue;
    const kena = !!lokal && gumpal > 0.05 && jarakRuas(lokal[0], lokal[1], x0, y0, x1, y1) < JANGKAU;
    if (!semua && !kena && !b.kena[i]) continue;   // sisi diam: tidak disentuh
    b.kena[i] = kena;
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
      if (kena && lokal) {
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
    b.jalur[i]!.setAttribute('d', `M${luar.join('L')}L${dalam.reverse().join('L')}Z`);
  }
}

function pasang(el: HTMLElement): Bingkai {
  const svg = document.createElementNS(NS, 'svg');
  svg.classList.add('bingkai-tinta');
  svg.setAttribute('aria-hidden', 'true');
  const titik = bentuk(el);
  const jalur = titik.map(() => { const p = document.createElementNS(NS, 'path'); p.setAttribute('fill', TINTA); svg.append(p); return p; });
  el.append(svg);
  el.classList.add('berbingkai');
  const b: Bingkai = { el, svg, jalur, kena: titik.map(() => false), titik, w: 0, h: 0, kuat: 0, benih: semua.length * 131, tampak: false };
  const ukur = (): void => {
    b.w = el.offsetWidth; b.h = el.offsetHeight;
    svg.setAttribute('viewBox', `-24 -24 ${b.w + 48} ${b.h + 48}`);
    gambar(b, performance.now() / 1000, null, true);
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
  addEventListener('pointermove', (e) => {
    if (e.pointerType !== 'mouse') return;
    px = e.clientX; py = e.clientY; adaPointer = true;
    if (!jalanB) { jalanB = true; requestAnimationFrame(frameBingkai); }
  }, { passive: true });
  document.documentElement.addEventListener('pointerleave', () => { adaPointer = false; });
}
