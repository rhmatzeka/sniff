// Jalur cerita: progres scroll (0..1) -> bab, pose kamera, geser bingkai, dan isyarat suara.
// Fungsi murni, tanpa three.js, supaya bisa diuji dan ringan.

export const CHAPTERS = 5;
export type Vec3 = [number, number, number];
export interface Pose {
  pos: Vec3;
  look: Vec3;
  fov: number;
}
interface Key extends Pose {
  p: number;
}

export const clamp01 = (p: number): number => (p > 0 ? (p < 1 ? p : 1) : 0);

/** Bab 1..5 (lima bagian sama panjang). */
export function chapterAt(p: number): number {
  return Math.min(CHAPTERS, Math.floor(clamp01(p) * CHAPTERS) + 1);
}

/** Waktu kejadian di jalur (progres 0..1). Dipakai adegan dan isyarat suara. */
export const T = {
  phoneOut: [0.17, 0.27],
  detectiveIn: [0.17, 0.27],
  scanStart: 0.4,
  cardsIn: [0.37, 0.42],
  cardsOut: [0.6, 0.64],
  cardLit: 0.42,
  cardGap: 0.035,
  canaryFly: [0.62, 0.74],
  snatch: [0.74, 0.78],
  stampDrop: [0.8, 0.86],
  stampLift: [0.88, 0.92],
} as const;

export const CUES = { type: 0.27, scan: 0.42, chirp: 0.62, snatch: 0.745, stamp: 0.86 } as const;
export type Cue = keyof typeof CUES;
const CUE_LIST = Object.keys(CUES) as Cue[];
const NONE: Cue[] = [];

export const KEYS: Key[] = [
  { p: 0, pos: [0, 5.6, 17], look: [0, 4.4, 2], fov: 48 },
  { p: 0.2, pos: [2.5, 3.4, 12], look: [-0.8, 2.4, 3], fov: 46 },
  { p: 0.27, pos: [2.4, 2.8, 11.5], look: [-2.2, 1.9, 2.6], fov: 46 },
  { p: 0.4, pos: [0.5, 3.0, 8.5], look: [0, 2.4, 0.5], fov: 44 },
  { p: 0.5, pos: [5.6, 3.6, 6.2], look: [0, 2.4, 0], fov: 42 },
  { p: 0.6, pos: [2.2, 3.4, 7.6], look: [0, 2.4, 0], fov: 42 },
  { p: 0.65, pos: [-0.4, 3.4, 11.5], look: [-1.5, 2.8, 2], fov: 46 },
  { p: 0.74, pos: [1.0, 3.0, 8.6], look: [-0.3, 2.5, 1], fov: 44 },
  { p: 0.8, pos: [0, 3.0, 9], look: [0, 2.4, 0.5], fov: 44 },
  { p: 0.86, pos: [0, 2.9, 8.4], look: [0, 2.4, 0.6], fov: 42 },
  { p: 1, pos: [0, 2.7, 7.6], look: [0, 2.3, 0.6], fov: 40 },
];

const ease = (t: number): number => t * t * (3 - 2 * t);

/** Pose kamera terinterpolasi (mulus, monoton per sumbu di antara dua keyframe). */
export function poseAt(progress: number, out?: Pose): Pose {
  const p = clamp01(progress);
  const o = out ?? { pos: [0, 0, 0], look: [0, 0, 0], fov: 0 };
  let i = 0;
  while (i < KEYS.length - 2 && p > KEYS[i + 1]!.p) i++;
  const a = KEYS[i]!;
  const b = KEYS[i + 1]!;
  const t = ease(clamp01((p - a.p) / (b.p - a.p)));
  for (let k = 0; k < 3; k++) {
    o.pos[k] = a.pos[k]! + (b.pos[k]! - a.pos[k]!) * t;
    o.look[k] = a.look[k]! + (b.look[k]! - a.look[k]!) * t;
  }
  o.fov = a.fov + (b.fov - a.fov) * t;
  return o;
}

/** Isyarat yang dilewati saat progres naik dari a ke b. */
export function cuesBetween(a: number, b: number): Cue[] {
  if (!(b > a)) return NONE;
  let out: Cue[] | null = null;
  for (const c of CUE_LIST) {
    if (CUES[c] > a && CUES[c] <= b) (out ??= []).push(c);
  }
  return out ?? NONE;
}

/** Pecahan layar untuk menggeser subjek: ke atas di HP (teks di bawah), ke samping di layar lebar. */
export function shiftAt(p: number, portrait: boolean, out: { x: number; y: number } = { x: 0, y: 0 }): { x: number; y: number } {
  if (portrait) {
    out.x = 0;
    out.y = 0.17;
  } else {
    out.x = 0.19 * Math.cos(Math.PI * 4 * clamp01(p));
    out.y = 0;
  }
  return out;
}

/** Bagian lokal 0..1 dari progres di dalam rentang [from, to]. */
export const span = (p: number, r: readonly [number, number]): number => clamp01((p - r[0]) / (r[1] - r[0]));
