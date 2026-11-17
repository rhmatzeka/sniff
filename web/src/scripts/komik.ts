// Halaman komik: adegan 1 = pembuka yang menjadi panel (diskrub gulir), sisanya panel yang mengalir natural. Satu loop rAF: progres gulir yang dihaluskan (lerp) menggeser
// tiap lapisan dengan kedalaman berbeda, menjalankan dorongan kamera halus tiap panel dan satu sapuan tinta, parallax pointer
// (atau ayun pelan di layar sentuh), gerak ambient, dan interaksi tahan & geser di bab 4.
// Hanya bagian yang terlihat diproses; geometri dihitung sekali (bukan tiap frame).
const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
const root = document.documentElement;
const n = (v: string | undefined): number => Number(v ?? 0);
const clamp = (v: number, lo = 0, hi = 1): number => (v < lo ? lo : v > hi ? hi : v);

interface Lap { el: HTMLElement; d: number; x: number; ax: number; per: number; rot: number; rper: number; fl: number; fper: number; pulse: number; grab: boolean; pz: number; lamp: boolean; rise: number; k: string }
interface Adegan { el: HTMLElement; top: number; h: number; kol: HTMLElement; lap: Lap[]; drift: { el: HTMLElement; d: number; dx: number }[]; intro: boolean; range: number; pg: HTMLElement; i: Record<string, HTMLElement>; spl: HTMLElement | null; sp: number; vis: boolean }

const adegan: Adegan[] = [...document.querySelectorAll<HTMLElement>('.adegan')].map((el) => ({
  el, top: 0, h: 0,
  kol: el.querySelector<HTMLElement>('.pg') as HTMLElement,
  lap: [...el.querySelectorAll<HTMLElement>('.ly')].map((l) => ({ el: l, d: n(l.dataset['d']), x: n(l.dataset['x']), ax: n(l.dataset['ax']), per: n(l.dataset['per']), rot: n(l.dataset['rot']), rper: n(l.dataset['rper']), fl: n(l.dataset['fl']), fper: n(l.dataset['fper']), pulse: n(l.dataset['pulse']), grab: l.dataset['grab'] === '1', pz: n(l.dataset['pz']), lamp: l.dataset['lamp'] === '1', rise: n(l.dataset['rise']), k: l.dataset['k'] ?? '' })),
  drift: [...el.querySelectorAll<HTMLElement>('.drift:not([data-i])')].map((d) => ({ el: d, d: n(d.dataset['d']), dx: n(d.dataset['dx']) })),
  intro: el.classList.contains('a1'), range: 1,
  pg: (el.querySelector<HTMLElement>('.s1cam') ?? el.querySelector<HTMLElement>('.pg')) as HTMLElement,
  i: Object.fromEntries([...el.querySelectorAll<HTMLElement>('[data-i],.mg,.inti')].map((e) => [e.dataset['i'] ?? (e.classList.contains('inti') ? 'T' : e.className.replace('mg ', '')), e])),
  spl: el.dataset['splotch'] === '1' ? el.querySelector<HTMLElement>('.panel-k.fr .isi') : null,
  sp: 0, vis: false,
}));
const wipe = document.querySelector<HTMLElement>('.wipe');
const wink = wipe?.querySelector<HTMLElement>('.wink') ?? null;
let wTop = 0, wPin = 1, wq = 0, wvis = false, wOn = false;

let VW = innerWidth, VH = innerHeight;
function ukur(): void {
  VW = innerWidth; VH = innerHeight;
  for (const a of adegan) { const r = a.el.getBoundingClientRect(); a.top = r.top + scrollY; a.h = r.height; if (a.intro) a.range = Math.max(1, (a.el.querySelector<HTMLElement>('.s1pin')?.offsetHeight ?? VH * 3) - VH); }
  if (wipe) { const r = wipe.getBoundingClientRect(); wTop = r.top + scrollY; wPin = Math.max(1, wipe.offsetHeight - ((wipe.firstElementChild as HTMLElement | null)?.offsetHeight ?? 0)); }
}

let px = 0, py = 0, tx = 0, ty = 0;
addEventListener('pointermove', (e) => {
  if (e.pointerType === 'touch') return;
  tx = (e.clientX / innerWidth) * 2 - 1;
  ty = (e.clientY / innerHeight) * 2 - 1;
}, { passive: true });

// tahan & geser: tangan robot di bab 4 mengikuti pointer yang ditahan
let hold = false, hx0 = 0, hy0 = 0, gx = 0, gy = 0, gtx = 0, gty = 0;
const kol4 = document.getElementById('kolase4');
kol4?.addEventListener('pointerdown', (e) => { hold = true; hx0 = e.clientX; hy0 = e.clientY; kol4.classList.add('pegang'); });
const lepas = (): void => { hold = false; gtx = 0; gty = 0; kol4?.classList.remove('pegang'); idle = 0; wake(); };
addEventListener('pointerup', lepas);
addEventListener('pointercancel', lepas);
addEventListener('pointermove', (e) => {
  if (!hold) return;
  gtx = clamp(e.clientX - hx0, -innerWidth * 0.3, innerWidth * 0.12);
  gty = clamp(e.clientY - hy0, -innerHeight * 0.2, innerHeight * 0.2);
}, { passive: true });

let raf = 0, last = 0;
const sfx = (name: string): void => { dispatchEvent(new CustomEvent('cek:sfx', { detail: name })); };
const flags: Record<string, boolean> = {};
function trig(key: string, now: boolean, off: boolean, name: string[]): void {
  if (now && !flags[key]) { flags[key] = true; for (const n of name) sfx(n); }
  else if (off) flags[key] = false;
}
let curScene = 0;
function scenePos(): void {
  let c = 1;
  adegan.forEach((a, i) => { if (a.top <= scrollY + VH * 0.55) c = i + 1; });
  if (c !== curScene) { curScene = c; dispatchEvent(new CustomEvent('cek:scene', { detail: c })); }
}
const ease = (q: number): number => q * q * (3 - 2 * q);
let anyVis = true, idle = 0;
function frame(now: number): void {
  raf = 0;
  const dt = Math.min(0.05, (now - last) / 1000 || 0.016);
  last = now;
  let delta = 0;
  const k = 1 - Math.exp(-dt * 7.5);
  const sy = scrollY, vh = VH; // baca sekali sebelum menulis style (hindari recalc paksa)
  const desk = VW >= 900;
  delta += Math.abs(tx - px) + Math.abs(ty - py) + Math.abs(gtx - gx) + Math.abs(gty - gy);
  px += (tx - px) * k;
  py += (ty - py) * k;
  gx += (gtx - gx) * k * 1.4;
  gy += (gty - gy) * k * 1.4;
  let any = false;
  for (const a of adegan) {
    if (!a.vis) continue;
    any = true;
    const p = a.intro ? (sy - a.top) / a.range : (sy + vh - a.top) / (a.h + vh);
    delta += Math.abs(p - a.sp);
    a.sp += (p - a.sp) * k;
    const s = clamp(a.sp, -0.1, 1.1) - 0.5;
    const g = desk ? 1 : 0.55;
    const us = clamp(a.sp);
    for (const l of a.lap) {
      const x = px * l.x * 14 * g + (l.grab ? gx : 0);
      let y = s * l.d * 12 * g + py * l.x * 7 * g + (l.grab ? gy / 8 : 0);
      let sc = 1 + l.pz * 0.45 * (clamp(a.sp, 0, 1.1) - 0.45);
      let sy2 = 1;
      if (a.intro && l.k) {
        if (l.k === 'bank') { sy2 = 0.1 + 0.9 * ease(clamp((us - 0.03) / 0.26)); y = 0; sc = 1; }
        else if (l.k === 'clouds') y += (1 - ease(clamp((us - 0.04) / 0.3))) * 100 + 26;
        else if (l.k === 'ground') y = (1 - ease(clamp((us - 0.28) / 0.22))) * 100;
        else if (l.k === 'fig') y += (1 - ease(clamp((us - 0.22) / 0.3))) * 92;
      }
      l.el.style.transform = `translate3d(${x.toFixed(1)}px,${y.toFixed(2)}%,0) scale(${sc.toFixed(3)},${(sc * sy2).toFixed(3)})`;
    }
    for (const d of a.drift) {
      const dy = s * d.d * vh * (desk ? 0.4 : 0.08);
      const ex = d.dx * (1 - ease(clamp(p / 0.45))) * VW * 0.5;
      d.el.style.transform = `translate3d(${(px * d.d * 5 + ex).toFixed(1)}px,${dy.toFixed(1)}px,0)`;
    }
    if (a.intro) {
      const I = a.i;
      const T = I['T'], L = I['L'], R = I['R'], CL = I['CL'], CR = I['CR'];
      if (T) T.style.transform = `translate3d(0,${(-ease(clamp(us / 0.26)) * vh * 0.95).toFixed(0)}px,0)`;
      const em = ease(clamp((us - 0.3) / 0.16));
      const ml = I['mg-l'], mr = I['mg-r'], mb = I['mg-b'];
      if (ml) ml.style.transform = `translate3d(${(-(1 - em) * 100).toFixed(1)}%,0,0)`;
      if (mr) mr.style.transform = `translate3d(${((1 - em) * 100).toFixed(1)}%,0,0)`;
      if (mb) mb.style.transform = `translate3d(0,${((1 - em) * 100).toFixed(1)}%,0)`;
      const ei = ease(clamp((us - 0.45) / 0.4)), ec = ease(clamp((us - 0.7) / 0.22));
      if (L) L.style.transform = `translate3d(${(-0.1 * VW * (1 - ei)).toFixed(0)}px,${(1.02 * vh * (1 - ei)).toFixed(0)}px,0)`;
      if (R) R.style.transform = `translate3d(${(0.12 * VW * (1 - ei)).toFixed(0)}px,${(1.05 * vh * (1 - ei)).toFixed(0)}px,0)`;
      if (CL) CL.style.transform = `translate3d(${(-1.0 * VW * (1 - ec)).toFixed(0)}px,0,0)`;
      if (CR) CR.style.transform = `translate3d(${(1.0 * VW * (1 - ec)).toFixed(0)}px,0,0)`;
      a.pg.style.transform = `scale(${(1 + 0.12 * ease(clamp((us - 0.58) / 0.4))).toFixed(3)})`;
    } else {
      a.pg.style.transform = `scale(${(1 + 0.08 * ease(clamp((p - 0.25) / 0.5))).toFixed(3)})`;
    }
    if (a.el.classList.contains('a1')) trig('ph', p > 0.55, p < 0.3, ['phone']);
    if (a.el.classList.contains('a3')) trig('gl', p > 0.3, p < 0.1, ['glitch']);
    if (a.el.classList.contains('a4')) trig('ch', p > 0.3, p < 0.1, ['chirp']);
    if (a.el.classList.contains('a5')) trig('st', p > 0.45, p < 0.2, ['thud']);
    if (a.spl) a.spl.style.setProperty('--ms', (30 + 300 * ease(clamp(p / 0.55))).toFixed(1));
  }
  if (wvis && wink) {
    const q = clamp((sy - wTop) / wPin);
    delta += Math.abs(q - wq);
    wq += (q - wq) * k;
    wink.style.transform = `translate3d(0,${(50 - 150 * wq).toFixed(2)}%,0)`;
    const on = wq > 0.003 && wq < 0.997;
    if (on !== wOn) { wOn = on; wink.classList.toggle('on', on); }
    trig('wh', q > 0.04, q < 0.01, ['whoosh']);
  }
  idle = delta < 0.0008 ? idle + 1 : 0;
  anyVis = (any || wvis) && idle < 12;
  if (anyVis) raf = requestAnimationFrame(frame);
}
const wake = (): void => {
  anyVis = true;
  idle = 0;
  if (!raf) { last = performance.now(); raf = requestAnimationFrame(frame); }
};

if (!reduce) {
  root.classList.add('gerak');
  ukur();
  // resize: tunda 150 ms, abaikan perubahan tinggi saja < 120 px (bilah alamat HP naik turun)
  let rw = innerWidth, rh = innerHeight, rt = 0;
  addEventListener('resize', () => {
    if (innerWidth === rw && Math.abs(innerHeight - rh) < 120) return;
    clearTimeout(rt);
    rt = window.setTimeout(() => { rw = innerWidth; rh = innerHeight; ukur(); wake(); }, 150);
  });
  addEventListener('load', ukur);
  const io = new IntersectionObserver((es) => {
    for (const e of es) {
      const a = adegan.find((x) => x.el === e.target);
      if (a) { a.vis = e.isIntersecting; a.el.classList.toggle('akt', e.isIntersecting); continue; }
    }
    wake();
  }, { rootMargin: '15% 0px 15% 0px' });
  for (const a of adegan) io.observe(a.el);
  if (wipe) new IntersectionObserver((es) => { for (const e of es) wvis = e.isIntersecting; wake(); }, { rootMargin: '20% 0px 20% 0px' }).observe(wipe);
  // gambar adegan berikutnya dimuat + didekode sebelum tiba (tanpa kedip saat masuk)
  const near = new IntersectionObserver((es) => {
    for (const e of es) {
      if (!e.isIntersecting) continue;
      near.unobserve(e.target);
      for (const im of e.target.querySelectorAll<HTMLImageElement>('img')) { im.decode().catch(() => {}); }
    }
  }, { rootMargin: '150% 0px 150% 0px' });
  for (const a of adegan) near.observe(a.el);
  addEventListener('scroll', scenePos, { passive: true });
  addEventListener('scroll', wake, { passive: true });
  addEventListener('pointermove', wake, { passive: true });
}
