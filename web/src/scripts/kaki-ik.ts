// Siklus jalan detektif pembuka (kinematika balik dua ruas). Satuan = ruang gambar walker() (900x1200), dipakai saat build
// (pose diam di Kaki.astro) dan tiap frame di komik.ts. Detektif menghadap kiri dan berjalan di tempat:
// kaki tumpu menempel tanah dan terseret ke belakang (+x) dengan lutut hampir lurus, tumit naik saat mendorong,
// kaki ayun terangkat dengan lutut menekuk, lalu mendarat di tumit. Pinggul turun sedikit saat kedua kaki menapak
// (langkah terbuka) supaya kaki tumpu tidak perlu molor; badan atas ikut turun sebesar `turun`.
import data from '../data/kaki-rig.json';

const { a: A, b: B, sol: SOL } = data.rig;
const TOE = data.rig.toe as [number, number];
const HEEL = data.rig.heel as [number, number];
const TANAH = 1068; // garis sol di ruang gambar
const ANK_Y = TANAH - SOL;
const PANGGUL_Y = ANK_Y - 244; // tinggi pinggul saat berdiri tegak di satu kaki (lutut ~20 derajat)
const LANGKAH = 124; // panjang langkah (maju-mundur kaki tumpu)
const ANGKAT = 34; // tinggi angkat kaki ayun
const TUMPU = 0.6; // bagian siklus kaki menapak
const JINJIT = data.rig.jinjit; // sudut sepatu saat tumit naik penuh
const TUMIT = data.rig.tumit; // sudut sepatu (ujung naik) saat mendarat di tumit
export const PINGGUL = { dekat: 432, jauh: 466 };
const NETRAL = { dekat: -40, jauh: 36 }; // posisi pergelangan relatif pinggul saat diam (kaki sedikit terbuka)
const MAKS = A + B - 1.5; // jangkauan kaki tumpu (sedikit di bawah lurus penuh)

const deg = 180 / Math.PI;
const lerp = (p: number, q: number, t: number): number => p + (q - p) * t;
const halus = (t: number): number => t * t * (3 - 2 * t);
const putar = ([x, y]: [number, number], d: number): [number, number] => { const r = d / deg; return [x * Math.cos(r) - y * Math.sin(r), x * Math.sin(r) + y * Math.cos(r)]; };

export interface Pose { paha: string; betis: string; sepatu: string; kx: number; ka: number; ks: number; p: { hip: [number, number]; knee: [number, number]; ank: [number, number]; th: number } }
interface Kaki { ax: number; ay: number; th: number; up: number; tumpu: boolean }

// pergelangan + sudut sepatu (derajat; negatif = tumit naik, positif = ujung naik) untuk fase f (0..1)
function siklus(hx: number, f: number): Kaki {
  if (f < TUMPU) {
    const u = f / TUMPU;
    const x = hx - LANGKAH / 2 + LANGKAH * u;
    if (u < 0.14) { // mendarat di tumit, telapak turun
      const th = TUMIT * (1 - halus(u / 0.14));
      const o = putar(HEEL, th);
      return { ax: x + HEEL[0] - o[0], ay: TANAH - o[1], th, up: 0, tumpu: true };
    }
    if (u > 0.7) { // tumit naik, bertumpu di ujung sepatu
      const th = JINJIT * Math.pow((u - 0.7) / 0.3, 1.4);
      const o = putar(TOE, th);
      return { ax: x + TOE[0] - o[0], ay: TANAH - o[1], th, up: 0, tumpu: true };
    }
    return { ax: x, ay: ANK_Y, th: 0, up: 0, tumpu: true };
  }
  const u = (f - TUMPU) / (1 - TUMPU), e = halus(u);
  const lift = Math.sin(Math.PI * Math.min(1, u * 1.12));
  // mulai dari pose jinjit akhir fase tumpu, berakhir tepat di pose mendarat-tumit (tanpa loncatan)
  const o0 = putar(TOE, JINJIT), o1 = putar(HEEL, TUMIT);
  const x0 = hx + LANGKAH / 2 + TOE[0] - o0[0], y0 = TANAH - o0[1];
  const x1 = hx - LANGKAH / 2 + HEEL[0] - o1[0], y1 = TANAH - o1[1];
  return { ax: lerp(x0, x1, e), ay: lerp(y0, y1, e) - ANGKAT * lift, th: lerp(JINJIT, TUMIT, e), up: lift, tumpu: false };
}

// kinematika balik: lutut menekuk ke depan (-x)
function ik(h: [number, number], ax: number, ay: number): [number, number, number, number] {
  let dx = ax - h[0], dy = ay - h[1];
  let d = Math.hypot(dx, dy);
  const max = A + B - 0.5;
  if (d > max) { dx *= max / d; dy *= max / d; d = max; ax = h[0] + dx; ay = h[1] + dy; }
  const al = Math.atan2(dy, dx), be = Math.acos(Math.max(-1, Math.min(1, (A * A + d * d - B * B) / (2 * A * d))));
  return [h[0] + A * Math.cos(al + be), h[1] + A * Math.sin(al + be), ax, ay];
}

const r1 = (n: number): string => n.toFixed(1);
function rakit(hx: number, hy: number, k: Kaki, w: number): Pose {
  const h: [number, number] = [hx, hy];
  const [kx, ky, fx, fy] = ik(h, k.ax, k.ay);
  return {
    paha: `translate(${r1(hx)} ${r1(hy)}) rotate(${r1(Math.atan2(ky - hy, kx - hx) * deg - 90)})`,
    betis: `translate(${r1(kx)} ${r1(ky)}) rotate(${r1(Math.atan2(fy - ky, fx - kx) * deg - 90)})`,
    sepatu: `translate(${r1(fx)} ${r1(fy)}) rotate(${r1(k.th)})`,
    kx: fx - 30, ka: 1 - 0.75 * k.up * w, ks: 1 - 0.45 * k.up * w,
    p: { hip: h, knee: [kx, ky], ank: [fx, fy], th: k.th },
  };
}

// pose dua kaki untuk fase f (kaki jauh berselisih setengah siklus) dan bobot jalan w (0 = diam, 1 = jalan penuh).
// `turun` = penurunan pinggul (satuan ruang gambar) yang juga diterapkan ke badan atas.
export function langkah(f: number, w: number): { dekat: Pose; jauh: Pose; turun: number } {
  const fr = (x: number): number => ((x % 1) + 1) % 1;
  const kk = (['dekat', 'jauh'] as const).map((s) => {
    const hx = PINGGUL[s];
    const c = siklus(hx, fr(s === 'dekat' ? f : f + 0.5));
    return { s, hx, k: { ax: lerp(hx + NETRAL[s], c.ax, w), ay: lerp(ANK_Y, c.ay, w), th: c.th * w, up: c.up, tumpu: c.tumpu || w < 1 } };
  });
  // pinggul serendah yang diperlukan agar setiap kaki yang menapak terjangkau tanpa molor
  let turun = 0;
  for (const { hx, k } of kk) {
    if (!k.tumpu) continue;
    const dx = k.ax - hx;
    const perlu = k.ay - Math.sqrt(Math.max(0, MAKS * MAKS - dx * dx)) - PANGGUL_Y;
    if (perlu > turun) turun = perlu;
  }
  const hy = PANGGUL_Y + turun;
  const [d, j] = kk.map(({ hx, k }) => rakit(hx, hy, k, w)) as [Pose, Pose];
  return { dekat: d, jauh: j, turun };
}

export const TANAH_Y = TANAH;
export const SOL_TOE = TOE, SOL_HEEL = HEEL, PANJANG = { A, B };
