// Adegan komik layar penuh, mengalir alami. Satu loop rAF: progres gulir yang dihaluskan (lerp) menggeser
// tiap lapisan dengan kedalaman berbeda, menjalankan zoom menembus dan tinta antar adegan, parallax pointer
// (atau ayun pelan di layar sentuh), gerak ambient, dan interaksi tahan & geser di bab 4.
// Hanya bagian yang terlihat diproses; geometri dihitung sekali (bukan tiap frame).
const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
const halus = matchMedia('(pointer: fine)');
const root = document.documentElement;
const n = (v: string | undefined): number => Number(v ?? 0);
const clamp = (v: number, lo = 0, hi = 1): number => (v < lo ? lo : v > hi ? hi : v);

interface Lap { el: HTMLElement; d: number; x: number; ax: number; per: number; rot: number; rper: number; fl: number; fper: number; pulse: number; grab: boolean; pz: number }
interface Adegan { el: HTMLElement; top: number; h: number; kol: HTMLElement; lap: Lap[]; drift: { el: HTMLElement; d: number; dx: number }[]; key: boolean; spl: HTMLElement | null; sp: number; vis: boolean }

const adegan: Adegan[] = [...document.querySelectorAll<HTMLElement>('.adegan')].map((el) => ({
  el, top: 0, h: 0,
  kol: el.querySelector<HTMLElement>('.kolase') as HTMLElement,
  lap: [...el.querySelectorAll<HTMLElement>('.ly')].map((l) => ({ el: l, d: n(l.dataset['d']), x: n(l.dataset['x']), ax: n(l.dataset['ax']), per: n(l.dataset['per']), rot: n(l.dataset['rot']), rper: n(l.dataset['rper']), fl: n(l.dataset['fl']), fper: n(l.dataset['fper']), pulse: n(l.dataset['pulse']), grab: l.dataset['grab'] === '1', pz: n(l.dataset['pz']) })),
  drift: [...el.querySelectorAll<HTMLElement>('.drift')].map((d) => ({ el: d, d: n(d.dataset['d']), dx: n(d.dataset['dx']) })),
  key: el.dataset['key'] === '1',
  spl: el.dataset['splotch'] === '1' ? el.querySelector<HTMLElement>('.panel-k.besar .isi') : null,
  sp: 0, vis: false,
}));
interface Pin { a: Adegan; pin: HTMLElement; wrap: HTMLElement; ink: HTMLElement | null; mark: HTMLElement | null; hostD: number; hostLy: boolean; K: number; dx: number; dy: number; H: number; kh: number; zs: number }
const pins: Pin[] = adegan.filter((a) => a.el.classList.contains('zs')).map((a) => {
  const mark = a.el.querySelector<HTMLElement>('.zmark');
  const host = mark?.parentElement ?? null;
  const hd = host ? n(host.dataset['d']) : 0;
  return { a, pin: a.el.querySelector<HTMLElement>('.zpin') as HTMLElement, wrap: a.el.querySelector<HTMLElement>('.zwrap') as HTMLElement, ink: a.el.querySelector<HTMLElement>('.tinta-k'), mark, hostD: hd, hostLy: !!host?.classList.contains('ly'), K: 8, dx: 0, dy: 0, H: 0, kh: 0, zs: 0 };
});
function offsetIn(el: HTMLElement, anc: HTMLElement): [number, number] {
  let x = 0, y = 0, e: HTMLElement | null = el;
  while (e && e !== anc) { x += e.offsetLeft; y += e.offsetTop; e = e.offsetParent as HTMLElement | null; }
  return [x, y];
}

function ukur(): void {
  const vw = innerWidth, vh = innerHeight;
  for (const a of adegan) { const r = a.el.getBoundingClientRect(); a.top = r.top + scrollY; a.h = r.height; }
  for (const q of pins) {
    q.H = q.pin.offsetHeight;
    q.kh = q.a.kol.offsetHeight;
    if (!q.mark || vw < 900) continue;
    const host = q.mark.parentElement as HTMLElement;
    const [hx, hy] = offsetIn(host, q.wrap);
    const mx = hx + (parseFloat(q.mark.style.left) / 100) * host.offsetWidth;
    const my = hy + (parseFloat(q.mark.style.top) / 100) * host.offsetHeight;
    const g = 1, sSet = 0.6;
    const dyPx = q.hostLy ? ((sSet * q.hostD * 12 * g) / 100) * host.offsetHeight : sSet * q.hostD * vh * 0.4;
    const ox = mx, oy = my + dyPx;
    q.wrap.style.transformOrigin = `${ox.toFixed(0)}px ${oy.toFixed(0)}px`;
    const kw = q.a.kol.offsetWidth, kh = q.a.kol.offsetHeight;
    const sw = n(q.mark.dataset['sw']) || 0.1, sh = n(q.mark.dataset['sh']) || 0.1;
    q.K = Math.max(vw / (sw * kw), vh / (sh * kh)) * 1.04;
    const [wx, wy] = offsetIn(q.wrap, q.a.el.querySelector('.zstick') as HTMLElement);
    q.dx = vw / 2 - (wx + ox);
    q.dy = vh / 2 - (wy + oy);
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
    const pq = pins.find((x) => x.a === a);
    const p = (scrollY + vh - a.top) / ((pq && desk ? pq.kh : a.h) + vh);
    a.sp += (p - a.sp) * k;
    const s = clamp(a.sp, -0.1, 1.1) - 0.5;
    const g = desk ? 1 : 0.55;
    for (const l of a.lap) {
      const x = px * l.x * 14 * g + (l.per ? Math.sin((t / l.per) * 6.2832) * l.ax : 0) + (l.grab ? gx : 0);
      const fk = l.fl ? Math.sin((t / l.fper) * 6.2832) * Math.sin(t * 2.3 + l.d) : 0;
      const y = s * l.d * 12 * g + py * l.x * 7 * g + (l.fl && l.d > 1 ? ((t / l.fper) % 1) * 1.2 : 0);
      const r = l.rper ? Math.sin((t / l.rper) * 6.2832) * l.rot : 0;
      const sc = (1 + l.pz * (clamp(a.sp, 0, 1.1) - 0.45)) * (1 + (l.pulse ? Math.sin((t / (l.per || 3)) * 6.2832) * l.pulse : 0) + fk * l.fl * 0.05);
      l.el.style.transform = `translate3d(${x.toFixed(1)}px,${(y + (l.grab ? gy / 8 : 0)).toFixed(2)}%,0) rotate(${r.toFixed(2)}deg) scale(${sc.toFixed(3)})`;
    }
    for (const d of a.drift) {
      const dy = s * d.d * vh * (desk ? 0.4 : 0.08);
      const ex = d.dx * (1 - ease(clamp(p / 0.45))) * innerWidth * 0.5;
      d.el.style.transform = `translate3d(${(px * d.d * 5 + ex).toFixed(1)}px,${dy.toFixed(1)}px,0)`;
    }
    if (desk) {
      const ek = ease(clamp(p / 0.5));
      const th = a.key ? 30 * (1 - ek) : 0;
      const ks = a.key ? 0.9 + 0.1 * ek : 1;
      a.kol.style.transform = `perspective(${a.key ? 900 : 1400}px) rotateX(${(th - py * 1.6).toFixed(2)}deg) rotateY(${(px * 1.6).toFixed(2)}deg) scale(${ks.toFixed(3)})`;
    }
    if (a.spl) a.spl.style.setProperty('--ms', (30 + 300 * ease(clamp(p / 0.55))).toFixed(1));
    const pr = pins.find((x) => x.a === a);
    if (pr && desk && pr.ink && pr.ink.classList.contains('rec')) pr.ink.style.transform = `translate3d(0,${(-ease(clamp((p - 0.1) / 0.6)) * 140).toFixed(2)}%,0)`;
  }
  if (desk) for (const q of pins) {
    if (!q.a.vis || !q.mark) continue;
    const start = q.kh * 0.55;
    const zp = clamp((scrollY - q.a.top - start) / Math.max(1, q.H - vh - start));
    q.zs += (zp - q.zs) * k;
    const z = clamp(q.zs / 0.72);
    const e = Math.pow(z, 2.0);
    const sc = 1 + (q.K - 1) * e;
    const m = ease(z);
    q.wrap.style.transform = `translate3d(${(q.dx * m).toFixed(1)}px,${(q.dy * m).toFixed(1)}px,0) scale(${sc.toFixed(3)})`;
    if (q.ink) q.ink.style.transform = `translate3d(0,${((1 - ease(clamp((q.zs - 0.6) / 0.38))) * 100).toFixed(2)}%,0)`;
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
    }
    wake();
  }, { rootMargin: '15% 0px 15% 0px' });
  for (const a of adegan) io.observe(a.el);
  const hero = document.querySelector('.pembuka');
  const latar = document.querySelector<HTMLElement>('.latar');
  if (hero) new IntersectionObserver((es) => root.classList.toggle('diam', !es[0]?.isIntersecting)).observe(hero);
  const kabutEl = document.querySelector<HTMLElement>('.kabut');
  const intiEl = document.querySelector<HTMLElement>('.inti');
  const geserLatar = (): void => {
    const f = clamp(scrollY / Math.max(1, innerHeight));
    if (latar) latar.style.transform = `scaleX(${(1 - 0.02 * f).toFixed(4)})`;
    if (kabutEl) kabutEl.style.transform = `scale(1,${(1 + 1.0 * f).toFixed(3)})`;
    if (intiEl) intiEl.style.transform = `translate3d(0,${(f * innerHeight * 0.4).toFixed(0)}px,0)`;
  };
  addEventListener('scroll', geserLatar, { passive: true });
  geserLatar();
  addEventListener('scroll', wake, { passive: true });
  addEventListener('pointermove', wake, { passive: true });
}
