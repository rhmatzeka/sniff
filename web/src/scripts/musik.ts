// Soundtrack noir jazz generatif (Web Audio, tanpa berkas audio): minor key, ~80 bpm swing.
// Bass berjalan, ride + sikat, piano listrik FM, terompet bisu sesekali, hujan tipis, dan SFX.
// Dimuat malas (dynamic import) hanya saat suara dinyalakan. Mesin tidak bergantung pada waktu nyata:
// schedule(dari, sampai) menjadwalkan peristiwa dalam waktu audio, jadi bisa dites dengan OfflineAudioContext.
const BPM = 80;
const BEAT = 60 / BPM;
const STEP = BEAT / 3; // triplet: swing 2:1 dengan langkah 0 dan 2
export const MAX_VOICES = 24;

type Q = 'm9' | 'm7' | 'm7b5' | '7b9' | 'mM7' | 'maj7' | '7' | 'maj7s11';
const IV: Record<Q, number[]> = { m9: [3, 7, 10, 14], m7: [3, 7, 10, 15], m7b5: [3, 6, 10, 15], '7b9': [4, 10, 13, 16], mM7: [3, 7, 11, 14], maj7: [4, 7, 11, 14], '7': [4, 10, 14, 16], maj7s11: [4, 7, 11, 18] };
type Ch = [number, Q]; // [pitch class, kualitas]
interface Scene { chords: Ch[]; piano: number; bass: boolean; ride: number; brush: number; trumpet: number; pluck: boolean; drone: number }
const A = 9, B = 11, C = 0, D = 2, E = 4, F = 5, G = 7;
const SCENES: Record<number, Scene> = {
  1: { chords: [[A, 'm9'], [D, 'm9'], [A, 'm9'], [E, '7b9']], piano: 1, bass: false, ride: 0, brush: 0, trumpet: 0, pluck: false, drone: 0 },
  2: { chords: [[B, 'm7b5'], [E, '7b9'], [A, 'm7'], [A, 'm7']], piano: 2, bass: true, ride: 1, brush: 0, trumpet: 0.25, pluck: false, drone: 0 },
  3: { chords: [[A, 'mM7'], [B, 'm7b5'], [E, '7b9'], [A, 'mM7']], piano: 2, bass: true, ride: 2, brush: 1, trumpet: 0.5, pluck: false, drone: 0 },
  4: { chords: [[A, 'm7'], [D, '7'], [G, 'maj7'], [C, 'maj7']], piano: 3, bass: true, ride: 1, brush: 0, trumpet: 0, pluck: true, drone: 0 },
  5: { chords: [[F, 'maj7s11'], [E, '7b9'], [A, 'm9'], [E, '7']], piano: 1, bass: false, ride: 0, brush: 0, trumpet: 0.3, pluck: false, drone: 1 },
};
const mf = (m: number): number => 440 * Math.pow(2, (m - 69) / 12);
const PENTA = [0, 3, 5, 7, 10];

export interface Engine { master: GainNode; schedule(from: number, to: number): void; setScene(i: number): void; sfx(name: string, at?: number): void; voices(): number }

export function createEngine(ctx: BaseAudioContext): Engine {
  const out = ctx.createGain();
  out.gain.value = 0.5;
  const comp = ctx.createDynamicsCompressor();
  comp.threshold.value = -18; comp.knee.value = 8; comp.ratio.value = 12; comp.attack.value = 0.004; comp.release.value = 0.2;
  const shaper = ctx.createWaveShaper();
  const curve = new Float32Array(2048);
  for (let i = 0; i < curve.length; i++) curve[i] = Math.tanh(((i / (curve.length - 1)) * 2 - 1) * 1.5) * 0.9;
  shaper.curve = curve;
  out.connect(comp).connect(shaper).connect(ctx.destination);
  const rev = ctx.createConvolver();
  const ir = ctx.createBuffer(2, Math.floor(ctx.sampleRate * 1.8), ctx.sampleRate);
  for (let c = 0; c < 2; c++) { const d = ir.getChannelData(c); for (let i = 0; i < d.length; i++) d[i] = (Math.random() * 2 - 1) * Math.pow(1 - i / d.length, 2.6); }
  rev.buffer = ir;
  const revSend = ctx.createGain();
  revSend.gain.value = 0.22;
  revSend.connect(rev).connect(out);
  const nb = ctx.createBuffer(1, ctx.sampleRate * 2, ctx.sampleRate);
  { const d = nb.getChannelData(0); for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1; }

  let live: number[] = [];
  const room = (t: number): boolean => { live = live.filter((e) => e > t); return live.length < MAX_VOICES; };
  const use = (end: number): void => { live.push(end); };

  const noise = (t: number, dur: number, type: BiquadFilterType, f: number, q: number, peak: number, att: number, send = 0): void => {
    if (!room(t)) return;
    const s = ctx.createBufferSource();
    s.buffer = nb;
    s.loopStart = Math.random();
    s.loop = true;
    const fl = ctx.createBiquadFilter();
    fl.type = type; fl.frequency.value = f; fl.Q.value = q;
    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(peak, t + att);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
    s.connect(fl).connect(g).connect(out);
    if (send) g.connect(revSend);
    s.start(t, Math.random());
    s.stop(t + dur + 0.05);
    use(t + dur + 0.05);
  };
  const tone = (t: number, f0: number, f1: number, dur: number, peak: number, type: OscillatorType = 'sine', send = 0, att = 0.01): void => {
    if (!room(t)) return;
    const o = ctx.createOscillator();
    const g = ctx.createGain();
    o.type = type;
    o.frequency.setValueAtTime(f0, t);
    if (f1 !== f0) o.frequency.exponentialRampToValueAtTime(f1, t + Math.min(dur, 0.08 + dur * 0.4));
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(peak, t + att);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
    o.connect(g).connect(out);
    if (send) g.connect(revSend);
    o.start(t);
    o.stop(t + dur + 0.05);
    use(t + dur + 0.05);
  };
  const epiano = (t: number, f: number, dur: number, peak: number): void => {
    if (!room(t)) return;
    const car = ctx.createOscillator(), mod = ctx.createOscillator();
    const mg = ctx.createGain(), g = ctx.createGain();
    car.frequency.value = f; mod.frequency.value = f * 1.002;
    mg.gain.setValueAtTime(f * 1.3, t);
    mg.gain.exponentialRampToValueAtTime(f * 0.05, t + dur * 0.7);
    mod.connect(mg).connect(car.frequency);
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(peak, t + 0.006);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
    car.connect(g).connect(out);
    g.connect(revSend);
    car.start(t); mod.start(t);
    car.stop(t + dur + 0.05); mod.stop(t + dur + 0.05);
    use(t + dur + 0.05);
  };
  const bass = (t: number, m: number, dur: number): void => {
    const f = mf(m);
    tone(t, f * 1.03, f, dur, 0.34, 'sine', 0, 0.008);
    tone(t, f * 2.02, f * 2, dur * 0.5, 0.05, 'triangle', 0, 0.006);
  };
  const trumpet = (t: number, ms: number[], ds: number[]): void => {
    let x = t;
    ms.forEach((m, i) => {
      const dur = ds[i] ?? 0.5;
      if (!room(x)) return;
      const o = ctx.createOscillator(), fl = ctx.createBiquadFilter(), g = ctx.createGain(), lfo = ctx.createOscillator(), lg = ctx.createGain();
      o.type = 'sawtooth'; o.frequency.value = mf(m);
      fl.type = 'bandpass'; fl.frequency.value = 1250; fl.Q.value = 3.2;
      lfo.frequency.value = 5.4; lg.gain.value = 9;
      lfo.connect(lg).connect(o.detune);
      g.gain.setValueAtTime(0.0001, x);
      g.gain.exponentialRampToValueAtTime(0.11, x + 0.07);
      g.gain.exponentialRampToValueAtTime(0.0001, x + dur);
      o.connect(fl).connect(g).connect(out);
      g.connect(revSend);
      o.start(x); lfo.start(x); o.stop(x + dur + 0.05); lfo.stop(x + dur + 0.05);
      use(x + dur + 0.05);
      x += dur * 0.92;
    });
  };

  // hujan tipis sebagai alas (berlanjut) dan dengung adegan 5
  const bed = ctx.createBufferSource();
  bed.buffer = nb; bed.loop = true;
  const bf = ctx.createBiquadFilter(); bf.type = 'bandpass'; bf.frequency.value = 3600; bf.Q.value = 0.5;
  const bg = ctx.createGain(); bg.gain.value = 0.045;
  bed.connect(bf).connect(bg).connect(out);
  bed.start();
  const droneG = ctx.createGain(); droneG.gain.value = 0;
  for (const f of [55, 82.4, 110.6]) { const o = ctx.createOscillator(); o.type = 'sawtooth'; o.frequency.value = f; const lp = ctx.createBiquadFilter(); lp.frequency.value = 180; o.connect(lp).connect(droneG); o.start(); }
  droneG.connect(out);

  let scene = 1;
  let nextStep = -1;
  let t0 = 0;
  const sc = (): Scene => SCENES[scene] ?? SCENES[1]!;
  const pick = <T,>(a: T[]): T => a[Math.floor(Math.random() * a.length)] as T;

  function stepAt(n: number): void {
    const t = t0 + n * STEP;
    const k = ((n % 12) + 12) % 12; // posisi dalam bar (12 langkah triplet)
    const bar = Math.floor(n / 12);
    const S = sc();
    const ch = S.chords[((bar % 4) + 4) % 4] as Ch;
    const next = S.chords[(((bar + 1) % 4) + 4) % 4] as Ch;
    const root = 33 + ((ch[0] - 9 + 12) % 12);
    const upper = IV[ch[1]].map((i) => 48 + ch[0] + i);
    if (k % 3 === 0 && S.bass) {
      const beat = k / 3;
      const third = ch[1].startsWith('m') ? 3 : 4;
      const seq = [root, root + third, root + 7, 33 + ((next[0] - 9 + 12) % 12) + (bar % 2 ? 1 : -1)];
      bass(t, (seq[beat] as number) + (beat === 3 ? 0 : 0), BEAT * 0.9);
    }
    if (S.ride) {
      const hits = S.ride === 2 ? [0, 3, 5, 6, 9, 11] : [0, 3, 6, 9];
      if (hits.includes(k)) noise(t, 0.28, 'highpass', 6800, 0.7, k % 3 === 0 ? 0.05 : 0.03, 0.003);
    }
    if (S.brush && (k === 3 || k === 9)) noise(t, 0.2, 'bandpass', 2800, 0.8, 0.06, 0.03);
    if (S.brush && k === 5 && bar % 2) noise(t, 0.1, 'bandpass', 3400, 0.8, 0.025, 0.015);
    // piano
    const pn = S.piano;
    const comp = pn === 1 ? k === 0 && bar % 2 === 0 : pn === 2 ? k === 0 || k === 8 : k === 0 || k === 5 || k === 8;
    if (comp) {
      const vel = pn === 3 ? 0.05 : 0.07;
      const dur = pn === 3 ? 0.35 : pn === 1 ? BEAT * 3 : BEAT * 1.2;
      (S.pluck ? [upper[0], upper[2], upper[3]] : upper.slice(0, 3)).forEach((m, i) => epiano(t + i * 0.012, mf(m as number), dur, vel));
    }
    // frase terompet bisu tiap 4 bar
    if (S.trumpet && k === 0 && bar % 4 === 2 && Math.random() < S.trumpet + 0.4) {
      const base = 69;
      const n1 = Array.from({ length: 4 }, () => base + pick(PENTA) + (Math.random() < 0.3 ? 12 : 0));
      trumpet(t + STEP, n1, [0.5, 0.35, 0.5, 1.4]);
    }
    if (k === 0 && S.drone) droneG.gain.setTargetAtTime(0.1, t, 0.8);
    if (k === 0 && !S.drone) droneG.gain.setTargetAtTime(0, t, 0.8);
  }

  const SFX: Record<string, (t: number) => void> = {
    whoosh: (t) => { noise(t, 0.9, 'bandpass', 500, 1.2, 0.22, 0.25); },
    phone: (t) => { for (let i = 0; i < 2; i++) tone(t + i * 0.22, 190, 190, 0.16, 0.18, 'square', 0, 0.01); },
    glitch: (t) => { for (let i = 0; i < 4; i++) tone(t + i * 0.07, 800 + Math.random() * 2200, 600 + Math.random() * 1500, 0.05, 0.08, 'square', 0, 0.004); },
    chirp: (t) => { for (let i = 0; i < 3; i++) { tone(t + i * 0.16, 2300, 3700, 0.09, 0.07, 'sine', 0.2, 0.01); tone(t + i * 0.16 + 0.07, 3600, 2700, 0.07, 0.05, 'sine', 0.2, 0.01); } },
    thud: (t) => { tone(t, 150, 34, 0.9, 0.7, 'sine', 0.5, 0.004); noise(t, 0.35, 'lowpass', 1000, 0.7, 0.4, 0.004, 1); noise(t, 0.08, 'highpass', 2500, 0.7, 0.2, 0.002); },
  };

  return {
    master: out,
    schedule(from, to) {
      if (nextStep < 0) { t0 = from + 0.08; nextStep = 0; }
      while (t0 + nextStep * STEP < to) { stepAt(nextStep); nextStep++; }
    },
    setScene(i) { if (SCENES[i]) scene = i; },
    sfx(name, at) { SFX[name]?.(at ?? ctx.currentTime + 0.02); },
    voices() { return live.length; },
  };
}
