// Pengatur kualitas: kalau rata-rata fps < 45 selama 2 detik, turunkan satu level.
// Urutan: DPR dulu, lalu jumlah hujan, terakhir matikan post-processing.

export const MAX_LEVEL = 3;
const FPS_MIN = 45;
const WINDOW_SEC = 2;

export interface Env {
  devicePixelRatio: number;
  mobile: boolean;
}
export interface Settings {
  dpr: number;
  rain: number;
  post: boolean;
}

export function settingsFor(level: number, env: Env): Settings {
  const base = env.mobile ? 1.25 : Math.min(env.devicePixelRatio || 1, 1.5);
  const rain = env.mobile ? 400 : 1800;
  return {
    dpr: level >= 3 ? base : Math.max(0.75, base * 0.8),
    rain: level >= 2 ? rain : Math.round(rain / 2),
    post: level > 0,
  };
}

export interface Quality {
  level: number;
  /** Beri durasi frame (detik). true kalau level baru saja turun. */
  frame(dt: number): boolean;
}

export function createQuality(start = MAX_LEVEL): Quality {
  let acc = 0;
  let n = 0;
  const q: Quality = {
    level: start,
    frame(dt) {
      acc += dt;
      n += 1;
      if (acc < WINDOW_SEC) return false;
      const fps = n / acc;
      acc = 0;
      n = 0;
      if (fps < FPS_MIN && q.level > 0) {
        q.level -= 1;
        return true;
      }
      return false;
    },
  };
  return q;
}
