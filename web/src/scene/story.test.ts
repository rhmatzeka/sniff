import { describe, expect, it } from 'vitest';
import { CUES, KEYS, chapterAt, clamp01, cuesBetween, poseAt, shiftAt } from './story';

describe('chapterAt', () => {
  it('maps progress to chapter 1..5', () => {
    expect(chapterAt(0)).toBe(1);
    expect(chapterAt(0.19)).toBe(1);
    expect(chapterAt(0.2)).toBe(2);
    expect(chapterAt(0.45)).toBe(3);
    expect(chapterAt(0.7)).toBe(4);
    expect(chapterAt(0.99)).toBe(5);
    expect(chapterAt(1)).toBe(5);
  });
  it('clamps out of range progress', () => {
    expect(chapterAt(-3)).toBe(1);
    expect(chapterAt(9)).toBe(5);
    expect(clamp01(-0.5)).toBe(0);
    expect(clamp01(1.5)).toBe(1);
    expect(clamp01(Number.NaN)).toBe(0);
  });
});

describe('poseAt', () => {
  it('returns the first and last keyframes at the ends and clamps outside', () => {
    const first = KEYS[0]!;
    const last = KEYS[KEYS.length - 1]!;
    expect(poseAt(0).pos).toEqual(first.pos);
    expect(poseAt(-1).pos).toEqual(first.pos);
    expect(poseAt(1).look).toEqual(last.look);
    expect(poseAt(7).fov).toBe(last.fov);
  });
  it('is monotone per axis between every pair of keyframes', () => {
    for (let i = 0; i < KEYS.length - 1; i++) {
      const a = KEYS[i]!;
      const b = KEYS[i + 1]!;
      let prev = poseAt(a.p);
      for (let s = 1; s <= 40; s++) {
        const cur = poseAt(a.p + ((b.p - a.p) * s) / 40);
        for (let k = 0; k < 3; k++) {
          const dir = Math.sign(b.pos[k]! - a.pos[k]!);
          expect((cur.pos[k]! - prev.pos[k]!) * dir).toBeGreaterThanOrEqual(-1e-9);
          const dl = Math.sign(b.look[k]! - a.look[k]!);
          expect((cur.look[k]! - prev.look[k]!) * dl).toBeGreaterThanOrEqual(-1e-9);
        }
        prev = cur;
      }
    }
  });
  it('lies strictly between the keyframes for in-between progress', () => {
    const a = KEYS[1]!;
    const b = KEYS[2]!;
    const mid = poseAt((a.p + b.p) / 2);
    for (let k = 0; k < 3; k++) {
      const lo = Math.min(a.pos[k]!, b.pos[k]!);
      const hi = Math.max(a.pos[k]!, b.pos[k]!);
      expect(mid.pos[k]!).toBeGreaterThanOrEqual(lo - 1e-9);
      expect(mid.pos[k]!).toBeLessThanOrEqual(hi + 1e-9);
    }
  });
  it('reuses the output object and does not allocate arrays', () => {
    const out = poseAt(0.3);
    const again = poseAt(0.6, out);
    expect(again).toBe(out);
  });
});

describe('cuesBetween', () => {
  it('fires a cue once when progress crosses it upward', () => {
    const c = CUES.stamp;
    expect(cuesBetween(c - 0.01, c + 0.01)).toContain('stamp');
    expect(cuesBetween(c + 0.01, c + 0.02)).not.toContain('stamp');
    expect(cuesBetween(c + 0.01, c - 0.01)).not.toContain('stamp');
  });
  it('fires nothing for tiny moves that stay inside one chapter span', () => {
    expect(cuesBetween(0.01, 0.02)).toEqual([]);
  });
});

describe('shiftAt', () => {
  it('puts the subject in the upper part on portrait and aside on wide screens', () => {
    expect(shiftAt(0.5, true).y).toBeGreaterThan(0);
    expect(shiftAt(0.5, true).x).toBe(0);
    expect(shiftAt(0.3, false).x).not.toBe(0);
    expect(shiftAt(0.3, false).y).toBe(0);
  });
});
