// Suara prosedural (Web Audio): hujan + dengung malam, gedebuk saat stempel. Default mati, volume <= 0,5.
const btn = document.getElementById('suara') as HTMLButtonElement | null;
let ctx: AudioContext | null = null;
let master: GainNode;
let on = false;
const MASTER = 0.45;

function bangun(): AudioContext {
  const c = new AudioContext();
  master = c.createGain();
  master.gain.value = 0;
  const lim = c.createDynamicsCompressor();
  master.connect(lim).connect(c.destination);
  const buf = c.createBuffer(1, c.sampleRate * 2, c.sampleRate);
  const d = buf.getChannelData(0);
  let k = 0;
  for (let i = 0; i < d.length; i++) {
    k = k * 0.6 + (Math.random() * 2 - 1) * 0.4;
    d[i] = k * 1.6;
  }
  const lapis = (type: BiquadFilterType, f: number, gain: number): void => {
    const s = c.createBufferSource();
    s.buffer = buf;
    s.loop = true;
    const fl = c.createBiquadFilter();
    fl.type = type;
    fl.frequency.value = f;
    const g = c.createGain();
    g.gain.value = gain;
    s.connect(fl).connect(g).connect(master);
    s.start();
  };
  lapis('bandpass', 3800, 0.2);
  lapis('lowpass', 420, 0.16);
  const o = c.createOscillator();
  o.type = 'sawtooth';
  o.frequency.value = 55;
  const lp = c.createBiquadFilter();
  lp.frequency.value = 200;
  const g = c.createGain();
  g.gain.value = 0.05;
  o.connect(lp).connect(g).connect(master);
  o.start();
  return c;
}

function set(v: boolean): void {
  on = v;
  if (!btn) return;
  btn.setAttribute('aria-pressed', String(v));
  btn.setAttribute('aria-label', v ? 'Matikan suara' : 'Nyalakan suara');
  if (v) ctx ??= bangun();
  if (!ctx) return;
  if (v) void ctx.resume();
  master.gain.setTargetAtTime(v ? MASTER : 0, ctx.currentTime, 0.2);
  if (!v) {
    const c = ctx;
    setTimeout(() => {
      if (!on) void c.suspend();
    }, 900);
  }
}
btn?.addEventListener('click', () => set(!on));
document.addEventListener('visibilitychange', () => {
  if (document.hidden && on) set(false);
});
addEventListener('cek:stempel', () => {
  if (!ctx || !on) return;
  const t = ctx.currentTime + 0.02;
  const o = ctx.createOscillator();
  const g = ctx.createGain();
  o.frequency.setValueAtTime(150, t);
  o.frequency.exponentialRampToValueAtTime(36, t + 0.6);
  g.gain.setValueAtTime(0.7, t);
  g.gain.exponentialRampToValueAtTime(0.0001, t + 0.6);
  o.connect(g).connect(master);
  o.start(t);
  o.stop(t + 0.65);
});
