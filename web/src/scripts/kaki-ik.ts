// Siklus jalan detektif pembuka (kinematika balik dua ruas). Satuan = ruang gambar walker() (900x1200), dipakai saat build
// (pose diam di Kaki.astro) dan tiap frame di komik.ts. Detektif menghadap kiri dan berjalan di tempat:
// kaki tumpu menempel tanah dan terseret ke belakang (+x), kaki ayun terangkat, lutut menekuk, mendarat di tumit.
import data from '../data/kaki-rig.json';

const { a: A, b: B } = data.rig;
const SOL = 26; // sol bawah sepatu di bawah pergelangan (koordinat lokal sepatu)
const TOE: [number, number] = [-86, SOL];
const HEEL: [number, number] = [36, SOL];
const TANAH = 1068; // garis sol di ruang gambar
const ANK_Y = TANAH - SOL;
const LANGKAH = 150; // panjang langkah (maju-mundur kaki tumpu)
const ANGKAT = 38; // tinggi angkat kaki ayun
const TUMPU = 0.62; // bagian siklus kaki menapak
export const PINGGUL = { dekat: [432, 790] as [number, number], jauh: [470, 790] as [number, number] };
const NETRAL = { dekat: -58, jauh: 52 }; // posisi pergelangan relatif pinggul saat diam (kaki terbuka)

const deg = 180 / Math.PI;
const lerp = (p: number, q: number, t: number): number => p + (q - p) * t;
const halus = (t: number): number => t * t * (3 - 2 * t);
const putar = ([x, y]: [number, number], r: number): [number, number] => [x * Math.cos(r) - y * Math.sin(r), x * Math.sin(r) + y * Math.cos(r)];

export interface Pose { paha: string; betis: string; sepatu: string; kx: number; ka: number; ks: number; p: { hip: [number, number]; knee: [number, number]; ank: [number, number]; th: number } }

// posisi pergelangan + sudut sepatu (derajat; negatif = tumit naik, positif = ujung naik) untuk fase f (0..1)
function kaki(hx: number, f: number): { ax: number; ay: number; th: number; up: number } {
  if (f < TUMPU) {
    const u = f / TUMPU;
    const x = hx - LANGKAH / 2 + LANGKAH * u;
    if (u < 0.14) { // mendarat di tumit, telapak turun
      const th = 14 * (1 - halus(u / 0.14));
      const heel: [number, number] = [x + HEEL[0], TANAH];
      const o = putar(HEEL, th / deg);
      return { ax: heel[0] - o[0], ay: heel[1] - o[1], th, up: 0 };
    }
    if (u > 0.72) { // tumit naik, bertumpu di ujung sepatu
      const th = -30 * Math.pow((u - 0.72) / 0.28, 1.4);
      const toe: [number, number] = [x + TOE[0], TANAH];
      const o = putar(TOE, th / deg);
      return { ax: toe[0] - o[0], ay: toe[1] - o[1], th, up: 0 };
    }
    return { ax: x, ay: ANK_Y, th: 0, up: 0 };
  }
  const u = (f - TUMPU) / (1 - TUMPU), e = halus(u);
  const lift = Math.sin(Math.PI * Math.min(1, u * 1.15));
  // ujung sepatu masih di tanah saat mulai mengayun: pergelangan naik dari posisi jinjit
  const toeStart = putar(TOE, -30 / deg);
  const ay0 = TANAH - toeStart[1];
  // berakhir tepat di pose mendarat-tumit awal fase tumpu (tanpa loncatan)
  const s0 = putar(HEEL, 14 / deg);
  const ex = hx - LANGKAH / 2 + HEEL[0] - s0[0], ey = TANAH - s0[1];
  return { ax: lerp(hx + LANGKAH / 2 + (TOE[0] - toeStart[0]), ex, e), ay: lerp(ay0, ey, e) - ANGKAT * lift, th: lerp(-30, 14, e), up: lift };
}

// kinematika balik: lutut menekuk ke depan (-x)
function ik(h: [number, number], ax: number, ay: number): [number, number, number, number] {
  let dx = ax - h[0], dy = ay - h[1];
  let d = Math.hypot(dx, dy);
  const max = A + B - 0.5;
  if (d > max) { dx *= max / d; dy *= max / d; d = max; ax = h[0] + dx; ay = h[1] + dy; }
  const al = Math.atan2(dy, dx), be = Math.acos(Math.min(1, (A * A + d * d - B * B) / (2 * A * d)));
  return [h[0] + A * Math.cos(al + be), h[1] + A * Math.sin(al + be), ax, ay];
}

// pose satu kaki: fase f, bobot jalan w (0 = diam terbuka, 1 = siklus penuh)
export function pose(sisi: 'dekat' | 'jauh', f: number, w: number): Pose {
  const h = PINGGUL[sisi];
  const c = kaki(h[0], ((f % 1) + 1) % 1);
  const ax = lerp(h[0] + NETRAL[sisi], c.ax, w), ay = lerp(ANK_Y, c.ay, w), th = c.th * w;
  const [kx, ky, fx, fy] = ik(h, ax, ay);
  const r = (n: number): string => n.toFixed(1);
  return {
    paha: `translate(${r(h[0])} ${r(h[1])}) rotate(${r(Math.atan2(ky - h[1], kx - h[0]) * deg - 90)})`,
    betis: `translate(${r(kx)} ${r(ky)}) rotate(${r(Math.atan2(fy - ky, fx - kx) * deg - 90)})`,
    sepatu: `translate(${r(fx)} ${r(fy)}) rotate(${r(th)})`,
    kx: fx - 25, ka: 1 - 0.75 * c.up * w, ks: 1 - 0.45 * c.up * w,
    p: { hip: h, knee: [kx, ky], ank: [fx, fy], th },
  };
}
export const TANAH_Y = TANAH;
export const SOL_TOE = TOE, SOL_HEEL = HEEL, PANJANG = { A, B };
