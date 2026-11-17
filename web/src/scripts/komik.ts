// Adegan komik layar penuh, mengalir alami. Satu loop rAF: progres gulir yang dihaluskan (lerp) menggeser
// tiap lapisan dengan kedalaman berbeda, menjalankan zoom menembus dan tinta antar adegan, parallax pointer
// (atau ayun pelan di layar sentuh), gerak ambient, dan interaksi tahan & geser di bab 4.
// Hanya bagian yang terlihat diproses; geometri dihitung sekali (bukan tiap frame).
const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
const halus = matchMedia('(pointer: fine)');
const root = document.documentElement;
const n = (v: string | undefined): number => Number(v ?? 0);
const clamp = (v: number, lo = 0, hi = 1): number => (v < lo ? lo : v > hi ? hi : v);

interface Lap { el: HTMLElement; d: number; x: number; ax: number; per: number; rot: number; rper: number; fl: number; fper: number; pulse: number; grab: boolean }
interface Adegan { el: HTMLElement; top: number; h: number; kol: HTMLElement; lap: Lap[]; drift: { el: HTMLElement; d: number }[]; sp: number; vis: boolean }
interface Zoom { el: HTMLElement; zt: HTMLElement; ink: HTMLElement | null; top: number; h: number; K: number; dx: number; dy: number; sp: number; vis: boolean }

const adegan: Adegan[] = [...document.querySelectorAll<HTMLElement>('.adegan')].map((el) => ({
  el, top: 0, h: 0,
  kol: el.querySelector<HTMLElement>('.kolase') as HTMLElement,
  lap: [...el.querySelectorAll<HTMLElement>('.ly')].map((l) => ({ el: l, d: n(l.dataset['d']), x: n(l.dataset['x']), ax: n(l.dataset['ax']), per: n(l.dataset['per']), rot: n(l.dataset['rot']), rper: n(l.dataset['rper']), fl: n(l.dataset['fl']), fper: n(l.dataset['fper']), pulse: n(l.dataset['pulse']), grab: l.dataset['grab'] === '1' })),
  drift: [...el.querySelectorAll<HTMLElement>('.drift')].map((d) => ({ el: d, d: n(d.dataset['d']) })),
  sp: 0, vis: false,
}));
const zooms: Zoom[] = [...document.querySelectorAll<HTMLElement>('.zoom')].map((el) => ({
  el, zt: el.querySelector<HTMLElement>('.zt') as HTMLElement, ink: el.querySelector<HTMLElement>('.tinta-k'),
  top: 0, h: 0, K: 6, dx: 0, dy: 0, sp: 0, vis: false,
}));

function ukur(): void {
  const vw = innerWidth, vh = innerHeight;
  for (const a of adegan) { const r = a.el.getBoundingClientRect(); a.top = r.top + scrollY; a.h = r.height; }
  for (const z of zooms) {
    const r = z.el.getBoundingClientRect();
    z.top = r.top + scrollY; z.h = r.height;
    const w = z.zt.offsetWidth, h = z.zt.offsetHeight;
    const sw = n(z.el.dataset['sw']) || 0.8, sh = n(z.el.dataset['sh']) || 0.8;
    const oy = n(z.el.dataset['oy']) || 50, ox = n(z.el.dataset['ox']) || 50;
    z.K = Math.max(vw / (sw * w), vh / (sh * h)) * 1.1;
    z.dx = vw / 2 - (vw / 2 + (ox / 100 - 0.5) * w);
    z.dy = vh / 2 - (vh / 2 + (oy / 100 - 0.5) * h);
  }
}

let px = 0, py = 0, tx = 0, ty = 0, sentuh = !halus.matches;
addEventListener('pointermove', (e) => {
  if (e.pointerType === 'touch') return;
  sentuh = false;
  tx = (e.clientX / innerWidth) * 2 - 1;
  ty = (e.clientY / innerHeight) * 2 - 1;
}, { passive: true });

// tahan & geser: tangan robot di bab 4 mengikuti pointer yang ditahan
let hold = false, hx0 = 0, hy0 = 0, gx = 0, gy = 0, gtx = 0, gty = 0;
const kol4 = document.getElementById('kolase4');
kol4?.addEventListener('pointerdown', (e) => { hold = true; hx0 = e.clientX; hy0 = e.clientY; kol4.classList.add('pegang'); });
const lepas = (): void => { hold = false; gtx = 0; gty = 0; kol4?.classList.remove('pegang'); };
addEventListener('pointerup', lepas);
addEventListener('pointercancel', lepas);
addEventListener('pointermove', (e) => {
  if (!hold) return;
  gtx = clamp(e.clientX - hx0, -innerWidth * 0.3, innerWidth * 0.12);
  gty = clamp(e.clientY - hy0, -innerHeight * 0.2, innerHeight * 0.2);
}, { passive: true });

let raf = 0, t0 = 0, last = 0;
const ease = (q: number): number => q * q * (3 - 2 * q);
function frame(now: number): void {
  raf = 0;
  const dt = Math.min(0.05, (now - last) / 1000 || 0.016);
  last = now;
  const t = (now - t0) / 1000;
  const k = 1 - Math.exp(-dt * 7.5);
  const vh = innerHeight;
  const desk = innerWidth >= 900;
  if (sentuh) { tx = Math.sin(t * 0.45) * 0.6; ty = Math.cos(t * 0.37) * 0.4; }
  px += (tx - px) * k;
  py += (ty - py) * k;
  gx += (gtx - gx) * k * 1.4;
  gy += (gty - gy) * k * 1.4;
  let any = false;
  for (const a of adegan) {
    if (!a.vis) continue;
    any = true;
    const p = (scrollY + vh - a.top) / (a.h + vh);
    a.sp += (p - a.sp) * k;
    const s = clamp(a.sp, -0.1, 1.1) - 0.5;
    const g = desk ? 1 : 0.55;
    for (const l of a.lap) {
      const x = px * l.x * 14 * g + (l.per ? Math.sin((t / l.per) * 6.2832) * l.ax : 0) + (l.grab ? gx : 0);
      const fk = l.fl ? Math.sin((t / l.fper) * 6.2832) * Math.sin(t * 2.3 + l.d) : 0;
      const y = s * l.d * 12 * g + py * l.x * 7 * g + (l.fl && l.d > 1 ? ((t / l.fper) % 1) * 1.2 : 0);
      const r = l.rper ? Math.sin((t / l.rper) * 6.2832) * l.rot : 0;
      const sc = 1 + (l.pulse ? Math.sin((t / (l.per || 3)) * 6.2832) * l.pulse : 0) + fk * l.fl * 0.05;
      l.el.style.transform = `translate3d(${x.toFixed(1)}px,${(y + (l.grab ? gy / 8 : 0)).toFixed(2)}%,0) rotate(${r.toFixed(2)}deg) scale(${sc.toFixed(3)})`;
    }
    for (const d of a.drift) {
      const dy = s * d.d * vh * (desk ? 0.4 : 0.08);
      d.el.style.transform = `translate3d(${(px * d.d * 5).toFixed(1)}px,${dy.toFixed(1)}px,0)`;
    }
    if (desk) a.kol.style.transform = `perspective(1400px) rotateX(${(-py * 1.6).toFixed(2)}deg) rotateY(${(px * 1.6).toFixed(2)}deg)`;
  }
  for (const z of zooms) {
    if (!z.vis) continue;
    any = true;
    const p = clamp((scrollY - z.top) / Math.max(1, z.h - vh));
    z.sp += (p - z.sp) * k;
    const q = clamp(z.sp / 0.78);
    const e = Math.pow(q, 2.2);
    const s = 1 + (z.K - 1) * e;
    z.zt.style.transform = `translate3d(${(z.dx * ease(q)).toFixed(1)}px,${(z.dy * ease(q)).toFixed(1)}px,0) scale(${s.toFixed(3)})`;
    if (z.ink) z.ink.style.transform = `translate3d(0,${((1 - ease(clamp((z.sp - 0.62) / 0.36))) * 100).toFixed(2)}%,0)`;
  }
  if (any) raf = requestAnimationFrame(frame);
}
const wake = (): void => {
  if (!raf) { last = performance.now(); raf = requestAnimationFrame(frame); }
};

if (!reduce) {
  root.classList.add('gerak');
  ukur();
  addEventListener('resize', ukur);
  addEventListener('load', ukur);
  t0 = performance.now();
  const io = new IntersectionObserver((es) => {
    for (const e of es) {
      const a = adegan.find((x) => x.el === e.target);
      if (a) { a.vis = e.isIntersecting; a.el.classList.toggle('akt', e.isIntersecting); continue; }
      const z = zooms.find((x) => x.el === e.target);
      if (z) z.vis = e.isIntersecting;
    }
    wake();
  }, { rootMargin: '15% 0px 15% 0px' });
  for (const a of adegan) io.observe(a.el);
  for (const z of zooms) io.observe(z.el);
  const hero = document.querySelector('.pembuka');
  if (hero) new IntersectionObserver((es) => root.classList.toggle('diam', !es[0]?.isIntersecting)).observe(hero);
  addEventListener('scroll', wake, { passive: true });
  addEventListener('pointermove', wake, { passive: true });
}
