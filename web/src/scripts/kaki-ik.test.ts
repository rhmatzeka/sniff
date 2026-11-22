import { describe, expect, it } from 'vitest';
import { langkah, TANAH_Y, SOL_TOE, SOL_HEEL, PANJANG } from './kaki-ik';

const N = 600;
const putar = ([x, y]: [number, number], d: number): [number, number] => { const r = (d * Math.PI) / 180; return [x * Math.cos(r) - y * Math.sin(r), x * Math.sin(r) + y * Math.cos(r)]; };
const dekat = (f: number, w = 1) => langkah(f, w).dekat.p;
// titik sol terendah (ujung atau tumit) dalam ruang gambar
const solBawah = (f: number, w = 1): number => {
  const { ank, th } = dekat(f, w);
  return Math.max(...[SOL_TOE, SOL_HEEL].map((q) => ank[1] + putar(q, th)[1]));
};
// tekukan lutut (derajat): 0 = lurus
const tekuk = (f: number): number => {
  const { hip, knee, ank } = dekat(f);
  const a1 = Math.atan2(knee[1] - hip[1], knee[0] - hip[0]), a2 = Math.atan2(ank[1] - knee[1], ank[0] - knee[0]);
  return Math.abs(((a2 - a1) * 180) / Math.PI);
};

describe('siklus jalan detektif', () => {
  it('bergerak mulus tanpa loncatan pergelangan', () => {
    let max = 0;
    for (let i = 1; i <= N; i++) {
      const a = dekat((i - 1) / N).ank, b = dekat(i / N).ank;
      max = Math.max(max, Math.hypot(b[0] - a[0], b[1] - a[1]));
    }
    expect(max).toBeLessThan(4);
  });
  it('kaki tumpu menempel tanah sepanjang fase menapak', () => {
    for (let i = 0; i < N * 0.6; i++) expect(Math.abs(solBawah(i / N) - TANAH_Y)).toBeLessThan(0.6);
  });
  it('sepatu tidak pernah menembus tanah', () => {
    for (let i = 0; i < N; i++) expect(solBawah(i / N)).toBeLessThan(TANAH_Y + 0.6);
  });
  it('kaki ayun benar-benar terangkat', () => {
    expect(Math.min(...Array.from({ length: 60 }, (_, i) => solBawah(0.68 + (i / 60) * 0.25)))).toBeLessThan(TANAH_Y - 22);
  });
  it('kaki tumpu hampir lurus, kaki ayun menekuk (bukan jalan jongkok)', () => {
    for (let i = Math.round(N * 0.15); i < N * 0.42; i++) expect(tekuk(i / N)).toBeLessThan(25);
    expect(Math.max(...Array.from({ length: 40 }, (_, i) => tekuk(0.65 + (i / 40) * 0.2)))).toBeGreaterThan(35);
  });
  it('pinggul hanya turun sedikit (badan ikut, tidak loncat)', () => {
    let maxT = 0, maxJ = 0, prev = langkah(0, 1).turun;
    for (let i = 0; i <= N; i++) { const t = langkah(i / N, 1).turun; maxT = Math.max(maxT, t); maxJ = Math.max(maxJ, Math.abs(t - prev)); prev = t; }
    expect(maxT).toBeGreaterThan(0);
    expect(maxT).toBeLessThan(14);
    expect(maxJ).toBeLessThan(1.5);
  });
  it('panjang paha dan betis tetap (lutut tidak molor)', () => {
    for (let i = 0; i < N; i += 7) {
      const { hip, knee, ank } = langkah(i / N, 1).jauh.p;
      expect(Math.hypot(knee[0] - hip[0], knee[1] - hip[1])).toBeCloseTo(PANJANG.A, 0);
      expect(Math.hypot(ank[0] - knee[0], ank[1] - knee[1])).toBeCloseTo(PANJANG.B, 0);
    }
  });
  it('pose diam: kedua sepatu rata di tanah', () => {
    const p = langkah(0, 0);
    for (const s of ['dekat', 'jauh'] as const) {
      expect(p[s].p.th).toBeCloseTo(0, 6);
      expect(p[s].p.ank[1] + SOL_TOE[1]).toBeCloseTo(TANAH_Y, 1);
    }
  });
});
