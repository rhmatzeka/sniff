// Musik rekaman per adegan (Shane Ivers, silvermansound.com, CC BY 4.0) + efek suara sintetis.
// Dua elemen <audio> dipakai bergantian: satu untuk adegan aktif, satu memuat tetangganya. Jalur: elemen ->
// MediaElementSource -> gain per slot -> bus musik -> master -> kompresor -> keluaran, sehingga volume bisa
// dirampkan di iOS juga. Tidak ada yang diunduh sebelum suara dinyalakan.
export const MAX_VOICES = 24;
const FADE = 2;
const TRACKS = ['streetlight-serenade', 'signs-to-nowhere', 'mystery-unsolved', 'whats-the-angle', 'dark-flashes'];

export interface Engine { master: GainNode; setScene(i: number): void; start(): void; stop(): void; sfx(name: string, at?: number): void; voices(): number }
interface Slot { el: HTMLAudioElement; g: GainNode; track: number }

export function createEngine(ctx: BaseAudioContext): Engine {
  const out = ctx.createGain();
  out.gain.value = 0.5;
  const comp = ctx.createDynamicsCompressor();
  comp.threshold.value = -18; comp.knee.value = 8; comp.ratio.value = 12; comp.attack.value = 0.004; comp.release.value = 0.2;
  out.connect(comp).connect(ctx.destination);
  const bus = ctx.createGain();
  bus.gain.value = 0.45;
  bus.connect(out);

  // ---- musik
  const slots: Slot[] = [];
  const saved: Record<number, number> = {};
  let cur = -1, scene = 0, dir = 1, timer = 0, running = false;
  const slot = (): Slot => {
    const el = new Audio();
    el.preload = 'none';
    el.loop = true;
    const g = ctx.createGain();
    g.gain.value = 0;
    (ctx as AudioContext).createMediaElementSource(el).connect(g).connect(bus);
    const s = { el, g, track: 0 };
    slots.push(s);
    return s;
  };
  const load = (s: Slot, t: number): void => {
    if (s.track === t) return;
    if (s.track) saved[s.track] = s.el.currentTime;
    s.track = t;
    s.el.src = `/musik/${TRACKS[t - 1]}.mp3`;
    s.el.preload = 'auto';
    const at = saved[t] ?? 0;
    if (at) s.el.addEventListener('loadedmetadata', () => { s.el.currentTime = at; }, { once: true });
  };
  const ramp = (s: Slot, to: number, dur = FADE): void => {
    const now = (ctx as AudioContext).currentTime;
    s.g.gain.cancelScheduledValues(now);
    s.g.gain.setValueAtTime(s.g.gain.value, now);
    s.g.gain.linearRampToValueAtTime(to, now + dur);
  };
  const neighbour = (): number => (TRACKS[scene - 1 + dir] ? scene + dir : TRACKS[scene - 1 - dir] ? scene - dir : 0);
  const fadeIn = (tgt: Slot): void => {
    cur = slots.indexOf(tgt);
    for (const s of slots) ramp(s, s === tgt ? 1 : 0);
    void tgt.el.play().catch(() => {});
    timer = window.setTimeout(() => {
      for (const s of slots) if (s !== tgt) s.el.pause();
      const free = slots.find((s) => s !== tgt);
      const nx = neighbour();
      if (free && nx) load(free, nx);
    }, FADE * 1000 + 100);
  };
  const go = (): void => {
    if (!running || scene < 1 || scene > TRACKS.length) return;
    if (!slots.length) { slot(); slot(); }
    const tgt = slots.find((s) => s.track === scene);
    if (tgt && tgt === slots[cur]) return;
    window.clearTimeout(timer);
    if (tgt) { fadeIn(tgt); return; }
    if (cur < 0) { const first = slots[0] as Slot; load(first, scene); fadeIn(first); return; }
    // lompatan beberapa adegan: lagu yang keluar memudar cepat (0,6 dtk), baru slot dipakai ulang
    for (const s of slots) ramp(s, 0, 0.6);
    const want = scene;
    timer = window.setTimeout(() => {
      if (scene !== want) return;
      const free = slots[cur === 0 ? 1 : 0] ?? (slots[0] as Slot);
      load(free, want);
      fadeIn(free);
    }, 650);
  };
  // buka kunci kedua slot di dalam gestur pengguna (iOS): play lalu pause, tanpa suara (gain 0)
  const unlock = (): void => {
    const free = slots.find((s, i) => i !== cur);
    const nx = neighbour();
    if (!free || !nx) return;
    load(free, nx);
    void free.el.play().then(() => { if (slots[cur] !== free) { free.el.pause(); free.el.currentTime = saved[free.track] ?? 0; } }).catch(() => {});
  };

  // ---- efek suara
  const nb = ctx.createBuffer(1, ctx.sampleRate * 2, ctx.sampleRate);
  { const d = nb.getChannelData(0); for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1; }
  let live: number[] = [];
  const room = (t: number): boolean => { live = live.filter((e) => e > t); return live.length < MAX_VOICES; };
  const noise = (t: number, dur: number, type: BiquadFilterType, f: number, q: number, peak: number, att: number): void => {
    if (!room(t)) return;
    const s = ctx.createBufferSource();
    s.buffer = nb; s.loop = true;
    const fl = ctx.createBiquadFilter();
    fl.type = type; fl.frequency.value = f; fl.Q.value = q;
    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(peak, t + att);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
    s.connect(fl).connect(g).connect(out);
    s.start(t, Math.random()); s.stop(t + dur + 0.05);
    live.push(t + dur + 0.05);
  };
  const tone = (t: number, f0: number, f1: number, dur: number, peak: number, type: OscillatorType = 'sine', att = 0.01): void => {
    if (!room(t)) return;
    const o = ctx.createOscillator(), g = ctx.createGain();
    o.type = type;
    o.frequency.setValueAtTime(f0, t);
    if (f1 !== f0) o.frequency.exponentialRampToValueAtTime(f1, t + Math.min(dur, 0.08 + dur * 0.4));
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(peak, t + att);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
    o.connect(g).connect(out);
    o.start(t); o.stop(t + dur + 0.05);
    live.push(t + dur + 0.05);
  };
  const SFX: Record<string, (t: number) => void> = {
    whoosh: (t) => { noise(t, 0.9, 'bandpass', 500, 1.2, 0.22, 0.25); },
    phone: (t) => { for (let i = 0; i < 2; i++) tone(t + i * 0.22, 190, 190, 0.16, 0.18, 'square'); },
    glitch: (t) => { for (let i = 0; i < 4; i++) tone(t + i * 0.07, 800 + Math.random() * 2200, 600 + Math.random() * 1500, 0.05, 0.08, 'square', 0.004); },
    chirp: (t) => { for (let i = 0; i < 3; i++) { tone(t + i * 0.16, 2300, 3700, 0.09, 0.07); tone(t + i * 0.16 + 0.07, 3600, 2700, 0.07, 0.05); } },
    thud: (t) => { tone(t, 150, 34, 0.9, 0.7, 'sine', 0.004); noise(t, 0.35, 'lowpass', 1000, 0.7, 0.4, 0.004); noise(t, 0.08, 'highpass', 2500, 0.7, 0.2, 0.002); },
  };

  return {
    master: out,
    setScene(i) { dir = i >= scene ? 1 : -1; scene = i; go(); },
    start() { running = true; const s = slots[cur]; if (s) { ramp(s, 1); void s.el.play().catch(() => {}); } go(); unlock(); },
    stop() { running = false; window.clearTimeout(timer); window.setTimeout(() => { if (!running) for (const s of slots) s.el.pause(); }, 700); },
    sfx(name, at) { SFX[name]?.(at ?? ctx.currentTime + 0.02); },
    voices() { return live.length; },
  };
}
