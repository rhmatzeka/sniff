import { describe, expect, it } from 'vitest';
import { createQuality, settingsFor, MAX_LEVEL } from './quality';

function feed(q: ReturnType<typeof createQuality>, fps: number, seconds: number): void {
  const dt = 1 / fps;
  for (let t = 0; t < seconds; t += dt) q.frame(dt);
}

describe('quality', () => {
  it('drops one level after 2 seconds averaging 30 fps', () => {
    const q = createQuality();
    expect(q.level).toBe(MAX_LEVEL);
    feed(q, 30, 2.1);
    expect(q.level).toBe(MAX_LEVEL - 1);
  });
  it('keeps the level at 60 fps', () => {
    const q = createQuality();
    feed(q, 60, 10);
    expect(q.level).toBe(MAX_LEVEL);
  });
  it('does not react before 2 seconds have passed', () => {
    const q = createQuality();
    feed(q, 20, 1.5);
    expect(q.level).toBe(MAX_LEVEL);
  });
  it('never goes below level 0', () => {
    const q = createQuality();
    feed(q, 10, 60);
    expect(q.level).toBe(0);
  });
  it('reports a change through frame() so the caller can apply settings', () => {
    const q = createQuality();
    let changes = 0;
    for (let i = 0; i < 400; i++) if (q.frame(1 / 25)) changes++;
    expect(changes).toBeGreaterThanOrEqual(1);
  });
  it('lowers dpr first, then rain, then switches post off', () => {
    const env = { devicePixelRatio: 3, mobile: false };
    const s3 = settingsFor(3, env);
    const s2 = settingsFor(2, env);
    const s1 = settingsFor(1, env);
    const s0 = settingsFor(0, env);
    expect(s3.dpr).toBeLessThanOrEqual(1.5);
    expect(s2.dpr).toBeLessThan(s3.dpr);
    expect(s2.rain).toBe(s3.rain);
    expect(s1.rain).toBeLessThan(s2.rain);
    expect(s1.post).toBe(true);
    expect(s0.post).toBe(false);
  });
  it('uses dpr 1.25 and 400 raindrops on phones, at most 2000 on desktop', () => {
    expect(settingsFor(3, { devicePixelRatio: 3, mobile: true }).dpr).toBe(1.25);
    expect(settingsFor(3, { devicePixelRatio: 3, mobile: true }).rain).toBe(400);
    expect(settingsFor(3, { devicePixelRatio: 2, mobile: false }).rain).toBeLessThanOrEqual(2000);
  });
});
