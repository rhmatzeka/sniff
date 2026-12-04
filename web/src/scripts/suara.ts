import { t } from './bahasa';
// Tombol suara kanan-bawah + pilihan "Masuk dengan suara". Musik (musik.ts) dimuat malas saat suara dinyalakan.
const btn = document.getElementById('suara') as HTMLButtonElement | null;
const box = document.getElementById('masuk');
type Eng = { master: GainNode; setScene(i: number): void; start(): void; stop(): void; sfx(n: string): void };
let ctx: AudioContext | null = null;
let eng: Eng | null = null;
let on = false;
let scene = 1;
const VOL = 0.55;

async function nyala(): Promise<void> {
  ctx ??= new AudioContext();
  void ctx.resume(); // di dalam gestur, sebelum import malas
  if (!eng) {
    const m = await import('./musik');
    eng = m.createEngine(ctx) as Eng;
    eng.master.gain.value = 0;
    eng.setScene(scene);
  }
  await ctx.resume();
  eng.master.gain.setTargetAtTime(VOL, ctx.currentTime, 0.4);
  eng.start();
}
function mati(): void {
  if (!ctx || !eng) return;
  eng.stop();
  eng.master.gain.setTargetAtTime(0, ctx.currentTime, 0.2);
  const c = ctx;
  setTimeout(() => { if (!on) void c.suspend(); }, 900);
}
function set(v: boolean): void {
  on = v;
  btn?.setAttribute('aria-pressed', String(v));
  btn?.setAttribute('aria-label', v ? t('Matikan suara', 'Turn sound off') : t('Nyalakan suara', 'Turn sound on'));
  if (v) void nyala();
  else mati();
}
btn?.addEventListener('click', () => { box?.setAttribute('hidden', ''); set(!on); });
box?.querySelectorAll<HTMLButtonElement>('[data-suara]').forEach((b) => b.addEventListener('click', () => { box.setAttribute('hidden', ''); if (b.dataset['suara'] === '1') set(true); }));
document.addEventListener('visibilitychange', () => { if (document.hidden && on) set(false); });
addEventListener('cek:scene', (e) => { scene = (e as CustomEvent<number>).detail; if (eng && on) eng.setScene(scene); });
addEventListener('cek:sfx', (e) => eng && on && ctx && eng.sfx((e as CustomEvent<string>).detail));
