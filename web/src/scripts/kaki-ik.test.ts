import { describe, expect, it } from 'vitest';
import { pose, TANAH_Y, SOL_TOE, SOL_HEEL, PANJANG } from './kaki-ik';

const N = 600;
const putar = ([x, y]: [number, number], d: number): [number, number] => { const r = (d * Math.PI) / 180; return [x * Math.cos(r) - y * Math.sin(r), x * Math.sin(r) + y * Math.cos(r)]; };
// titik sol terendah (ujung atau tumit) dalam ruang gambar
const solBawah = (f: number, w = 1): number => {
  const { ank, th } = pose('dekat', f, w).p;
  return Math.max(...[SOL_TOE, SOL_HEEL].map((q) => ank[1] + putar(q, th)[1]));
};

describe('siklus jalan detektif', () => {
  it('bergerak mulus tanpa loncatan pergelangan', () => {
    let max = 0;
    for (let i = 1; i <= N; i++) {
      const a = pose('dekat', (i - 1) / N, 1).p.ank, b = pose('dekat', i / N, 1).p.ank;
      max = Math.max(max, Math.hypot(b[0] - a[0], b[1] - a[1]));
    }
    expect(max).toBeLessThan(4);
  });
  it('kaki tumpu menempel tanah sepanjang fase menapak', () => {
    for (let i = 0; i < N * 0.62; i++) expect(Math.abs(solBawah(i / N) - TANAH_Y)).toBeLessThan(0.6);
  });
  it('sepatu tidak pernah menembus tanah', () => {
    for (let i = 0; i < N; i++) expect(solBawah(i / N)).toBeLessThan(TANAH_Y + 0.6);
  });
  it('kaki ayun benar-benar terangkat', () => {
    expect(Math.min(...Array.from({ length: 60 }, (_, i) => solBawah(0.7 + (i / 60) * 0.25)))).toBeLessThan(TANAH_Y - 25);
  });
  it('panjang paha dan betis tetap (lutut tidak molor)', () => {
    for (let i = 0; i < N; i += 7) {
      const { hip, knee, ank } = pose('jauh', i / N, 1).p;
      expect(Math.hypot(knee[0] - hip[0], knee[1] - hip[1])).toBeCloseTo(PANJANG.A, 0);
      expect(Math.hypot(ank[0] - knee[0], ank[1] - knee[1])).toBeCloseTo(PANJANG.B, 0);
    }
  });
  it('pose diam: kedua sepatu rata di tanah', () => {
    for (const s of ['dekat', 'jauh'] as const) {
      const { ank, th } = pose(s, 0.3, 0).p;
      expect(th).toBe(0);
      expect(ank[1] + SOL_TOE[1]).toBeCloseTo(TANAH_Y, 1);
    }
  });
});
