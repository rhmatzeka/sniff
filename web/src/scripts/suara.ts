// Tombol suara kanan-bawah + pilihan "Masuk dengan suara". Musik (musik.ts) dimuat malas saat suara dinyalakan.
const btn = document.getElementById('suara') as HTMLButtonElement | null;
const box = document.getElementById('masuk');
type Eng = { master: GainNode; schedule(a: number, b: number): void; setScene(i: number): void; sfx(n: string): void };
let ctx: AudioContext | null = null;
let eng: Eng | null = null;
let timer = 0;
let on = false;
const VOL = 0.5;

async function nyala(): Promise<void> {
  ctx ??= new AudioContext();
  if (!eng) {
    const m = await import('./musik');
    eng = m.createEngine(ctx) as Eng;
    eng.master.gain.value = 0;
  }
  await ctx.resume();
  eng.master.gain.setTargetAtTime(VOL, ctx.currentTime, 0.4);
  const c = ctx, e = eng;
  window.clearInterval(timer);
  timer = window.setInterval(() => e.schedule(c.currentTime, c.currentTime + 0.14), 25);
}
function mati(): void {
  window.clearInterval(timer);
  if (!ctx || !eng) return;
  eng.master.gain.setTargetAtTime(0, ctx.currentTime, 0.2);
  const c = ctx;
  setTimeout(() => { if (!on) void c.suspend(); }, 900);
}
function set(v: boolean): void {
  on = v;
  btn?.setAttribute('aria-pressed', String(v));
  btn?.setAttribute('aria-label', v ? 'Matikan suara' : 'Nyalakan suara');
  if (v) void nyala();
  else mati();
}
btn?.addEventListener('click', () => { box?.setAttribute('hidden', ''); set(!on); });
box?.querySelectorAll<HTMLButtonElement>('[data-suara]').forEach((b) => b.addEventListener('click', () => { box.setAttribute('hidden', ''); if (b.dataset['suara'] === '1') set(true); }));
document.addEventListener('visibilitychange', () => { if (document.hidden && on) set(false); });
addEventListener('cek:scene', (e) => eng && on && eng.setScene((e as CustomEvent<number>).detail));
addEventListener('cek:sfx', (e) => eng && on && ctx && eng.sfx((e as CustomEvent<string>).detail));
