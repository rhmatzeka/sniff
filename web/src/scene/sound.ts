// Suara prosedural dengan Web Audio. Default mati; volume master <= 0,6.
import type { Cue } from './story';

export const MASTER_MAX = 0.6;
const MASTER = 0.5;

export interface Sound {
  readonly on: boolean;
  enable(): Promise<void>;
  disable(): void;
  cue(c: Cue): void;
  /** false saat bagian cerita tidak terlihat atau tab tersembunyi. */
  setActive(active: boolean): void;
}

export function createSound(): Sound {
  let ctx: AudioContext | null = null;
  let master: GainNode;
  let on = false;
  let active = true;
  let hidden = typeof document !== 'undefined' && document.hidden;
  const last: Partial<Record<Cue, number>> = {};

  let cached: AudioBuffer | null = null;
  const noiseBuf = (c: AudioContext): AudioBuffer => {
    if (cached) return cached;
    const b = c.createBuffer(1, c.sampleRate * 2, c.sampleRate);
    const d = b.getChannelData(0);
    let k = 0;
    for (let i = 0; i < d.length; i++) {
      k = k * 0.6 + (Math.random() * 2 - 1) * 0.4;
      d[i] = k * 1.6;
    }
    cached = b;
    return b;
  };

  function build(): AudioContext {
    const c = new AudioContext();
    master = c.createGain();
    master.gain.value = 0;
    // Pembatas puncak supaya letupan tidak melewati batas volume master.
    const lim = c.createDynamicsCompressor();
    lim.threshold.value = -14;
    lim.knee.value = 6;
    lim.ratio.value = 12;
    lim.attack.value = 0.003;
    lim.release.value = 0.15;
    master.connect(lim).connect(c.destination);
    const nb = noiseBuf(c);
    const layer = (type: BiquadFilterType, f: number, q: number, gain: number): void => {
      const s = c.createBufferSource();
      s.buffer = nb;
      s.loop = true;
      const fl = c.createBiquadFilter();
      fl.type = type;
      fl.frequency.value = f;
      fl.Q.value = q;
      const g = c.createGain();
      g.gain.value = gain;
      s.connect(fl).connect(g).connect(master);
      s.start();
    };
    layer('bandpass', 3800, 0.5, 0.2);
    layer('lowpass', 420, 0.7, 0.16);
    const hum = c.createGain();
    hum.gain.value = 0.06;
    const lp = c.createBiquadFilter();
    lp.type = 'lowpass';
    lp.frequency.value = 200;
    for (const f of [55, 55.6, 82.5]) {
      const o = c.createOscillator();
      o.type = 'sawtooth';
      o.frequency.value = f;
      o.connect(lp);
      o.start();
    }
    lp.connect(hum).connect(master);
    const lfo = c.createOscillator();
    const lg = c.createGain();
    lfo.frequency.value = 0.11;
    lg.gain.value = 0.025;
    lfo.connect(lg).connect(hum.gain);
    lfo.start();
    return c;
  }

  const apply = (): void => {
    if (!ctx) return;
    const t = on && active && !hidden ? MASTER : 0;
    master.gain.setTargetAtTime(Math.min(t, MASTER_MAX), ctx.currentTime, 0.2);
    if (t === 0) {
      const c = ctx;
      setTimeout(() => {
        if (!(on && active && !hidden)) void c.suspend();
      }, 900);
    } else void ctx.resume();
  };
  if (typeof document !== 'undefined') {
    document.addEventListener('visibilitychange', () => {
      hidden = document.hidden;
      apply();
    });
  }

  const tone = (t: number, f0: number, f1: number, dur: number, gain: number, type: OscillatorType = 'sine'): void => {
    const c = ctx!;
    const o = c.createOscillator();
    const g = c.createGain();
    o.type = type;
    o.frequency.setValueAtTime(f0, t);
    o.frequency.exponentialRampToValueAtTime(f1, t + dur);
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(gain, t + Math.min(0.02, dur / 3));
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
    o.connect(g).connect(master);
    o.start(t);
    o.stop(t + dur + 0.05);
  };
  const burst = (t: number, dur: number, type: BiquadFilterType, f: number, gain: number, f2 = f): void => {
    const c = ctx!;
    const s = c.createBufferSource();
    s.buffer = noiseBuf(c);
    const fl = c.createBiquadFilter();
    fl.type = type;
    fl.frequency.setValueAtTime(f, t);
    fl.frequency.exponentialRampToValueAtTime(f2, t + dur);
    const g = c.createGain();
    g.gain.setValueAtTime(gain, t);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
    s.connect(fl).connect(g).connect(master);
    s.start(t);
    s.stop(t + dur + 0.05);
  };

  const fx: Record<Cue, (t: number) => void> = {
    type: (t) => {
      let x = t;
      for (let i = 0; i < 12; i++) {
        x += 0.07 + Math.random() * 0.09;
        burst(x, 0.025, 'bandpass', 2600 + Math.random() * 800, 0.35);
      }
      tone(x + 0.08, 1500, 1500, 0.12, 0.05);
    },
    scan: (t) => {
      tone(t, 220, 1700, 1.1, 0.1, 'triangle');
      burst(t, 1.1, 'bandpass', 400, 0.18, 4000);
    },
    chirp: (t) => {
      for (let i = 0; i < 3; i++) {
        tone(t + i * 0.16, 2300, 3700, 0.09, 0.1);
        tone(t + i * 0.16 + 0.07, 3600, 2700, 0.07, 0.07);
      }
    },
    snatch: (t) => {
      burst(t, 0.1, 'bandpass', 1800, 0.4);
      tone(t, 260, 90, 0.14, 0.14, 'square');
    },
    stamp: (t) => {
      tone(t, 150, 36, 0.6, 0.7);
      burst(t, 0.3, 'lowpass', 1100, 0.5, 120);
      burst(t, 0.09, 'highpass', 2500, 0.3);
    },
  };

  return {
    get on() {
      return on;
    },
    async enable() {
      on = true;
      ctx ??= build();
      apply();
    },
    disable() {
      on = false;
      apply();
    },
    setActive(a) {
      if (a === active) return;
      active = a;
      apply();
    },
    cue(c) {
      if (!ctx || !on || !active || hidden) return;
      const now = performance.now();
      if (now - (last[c] ?? -1e9) < 600) return;
      last[c] = now;
      fx[c](ctx.currentTime + 0.02);
    },
  };
}
