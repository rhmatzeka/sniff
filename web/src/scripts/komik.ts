// Adegan komik berlapis. Satu loop rAF: progres gulir yang dihaluskan (lerp) menggeser tiap lapisan
// dengan kedalaman berbeda, ditambah parallax pointer (atau ayun pelan di layar sentuh) dan gerak ambient.
// Hanya adegan yang terlihat diproses; geometri dihitung sekali (bukan tiap frame).
const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
const lebar = matchMedia('(min-width: 900px)');
const halus = matchMedia('(pointer: fine)');
const root = document.documentElement;

interface Lap { el: HTMLElement; d: number; x: number; ax: number; per: number; rot: number; rper: number; fl: number; fper: number; pulse: number }
interface Adegan { el: HTMLElement; top: number; h: number; cam: HTMLElement | null; kol: HTMLElement; lap: Lap[]; drift: { el: HTMLElement; d: number }[]; pops: HTMLElement[]; sp: number; vis: boolean }

const n = (v: string | undefined): number => Number(v ?? 0);
const adegan: Adegan[] = [...document.querySelectorAll<HTMLElement>('.adegan')].map((el) => ({
  el,
  top: 0,
  h: 0,
  cam: null,
  kol: el.querySelector<HTMLElement>('.kolase') as HTMLElement,
  lap: [...el.querySelectorAll<HTMLElement>('.ly')].map((l) => ({ el: l, d: n(l.dataset['d']), x: n(l.dataset['x']), ax: n(l.dataset['ax']), per: n(l.dataset['per']), rot: n(l.dataset['rot']), rper: n(l.dataset['rper']), fl: n(l.dataset['fl']), fper: n(l.dataset['fper']), pulse: n(l.dataset['pulse']) })),
  drift: [...el.querySelectorAll<HTMLElement>('.drift')].map((d) => ({ el: d, d: n(d.dataset['d']) })),
  pops: [...el.querySelectorAll<HTMLElement>('.pop')],
  sp: -0.2,
  vis: false,
}));
const cams = [...document.querySelectorAll<HTMLElement>('.panel-k:not(.inset) .cam')];

function ukur(): void {
  for (const a of adegan) {
    const r = a.el.getBoundingClientRect();
    a.top = r.top + scrollY;
    a.h = r.height;
  }
}

const clamp = (v: number, lo: number, hi: number): number => (v < lo ? lo : v > hi ? hi : v);
const prog = (a: Adegan, vh: number): number =>
  lebar.matches ? (scrollY - a.top) / Math.max(1, a.h - vh) : (scrollY + vh - a.top) / (a.h + vh) * 1.25 - 0.1;

function stempelHit(el: HTMLElement): void {
  if (el.classList.contains('stempel-k') && !el.classList.contains('on')) dispatchEvent(new CustomEvent('cek:stempel'));
}

function bukaBeat(a: Adegan, p: number): void {
  for (const el of a.pops) {
    const on = lebar.matches ? p >= Number(el.dataset['t']) : el.getBoundingClientRect().top < innerHeight * 0.86;
    if (on && !el.classList.contains('on')) stempelHit(el);
    if (lebar.matches || on) el.classList.toggle('on', on);
  }
}

let px = 0, py = 0, tx = 0, ty = 0;
let sentuh = !halus.matches;
addEventListener('pointermove', (e) => {
  if (e.pointerType === 'touch') return;
  sentuh = false;
  tx = (e.clientX / innerWidth) * 2 - 1;
  ty = (e.clientY / innerHeight) * 2 - 1;
}, { passive: true });

let raf = 0;
let t0 = 0;
let last = 0;
function frame(now: number): void {
  raf = 0;
  const dt = Math.min(0.05, (now - last) / 1000 || 0.016);
  last = now;
  const t = (now - t0) / 1000;
  const k = 1 - Math.exp(-dt * 7.5);
  const vh = innerHeight;
  const desk = lebar.matches;
  if (sentuh) {
    tx = Math.sin(t * 0.45) * 0.6;
    ty = Math.cos(t * 0.37) * 0.4;
  }
  px += (tx - px) * k;
  py += (ty - py) * k;
  let any = false;
  for (const a of adegan) {
    if (!a.vis) continue;
    any = true;
    const p = prog(a, vh);
    a.sp += (p - a.sp) * k;
    bukaBeat(a, p);
    const s = clamp(a.sp, -0.2, 1.1) - 0.4;
    const g = desk ? 1 : 0.55;
    for (const l of a.lap) {
      const x = px * l.x * 14 * g + (l.per ? Math.sin((t / l.per) * 6.2832) * l.ax : 0);
      const y = s * l.d * 7 * g + py * l.x * 7 * g;
      const r = l.rper ? Math.sin((t / l.rper) * 6.2832) * l.rot : l.rot * 0;
      const sc = 1 + (l.pulse ? Math.sin((t / (l.per || 3)) * 6.2832) * l.pulse : 0);
      l.el.style.transform = `translate3d(${x.toFixed(1)}px,${y.toFixed(2)}%,0) rotate(${r.toFixed(2)}deg) scale(${sc.toFixed(3)})`;
      if (l.fl) l.el.style.opacity = (1 - l.fl * (0.5 + 0.5 * Math.sin((t / l.fper) * 6.2832) * Math.sin(t * 2.3 + l.d))).toFixed(3);
    }
    for (const d of a.drift) {
      const dy = s * d.d * vh * (desk ? 0.3 : 0.05);
      d.el.style.transform = `translate3d(${(px * d.d * 5).toFixed(1)}px,${dy.toFixed(1)}px,0)`;
    }
    if (desk) a.kol.style.transform = `perspective(1200px) rotateX(${(-py * 2.5).toFixed(2)}deg) rotateY(${(px * 2.5).toFixed(2)}deg)`;
    const cam = 1.05 - 0.05 * clamp(a.sp, 0, 1);
    for (const c of cams) if (a.el.contains(c)) c.style.transform = `scale(${cam.toFixed(3)})`;
  }
  if (any) raf = requestAnimationFrame(frame);
}
const wake = (): void => {
  if (!raf) {
    last = performance.now();
    raf = requestAnimationFrame(frame);
  }
};

if (reduce) {
  for (const el of document.querySelectorAll<HTMLElement>('.pop')) el.classList.add('on');
} else {
  root.classList.add('gerak');
  ukur();
  addEventListener('resize', ukur);
  addEventListener('load', ukur);
  t0 = performance.now();
  const io = new IntersectionObserver(
    (es) => {
      for (const e of es) {
        const a = adegan.find((x) => x.el === e.target);
        if (!a) continue;
        a.vis = e.isIntersecting;
        a.el.classList.toggle('akt', e.isIntersecting);
        if (!e.isIntersecting) for (const l of a.lap) l.el.style.willChange = '';
      }
      wake();
    },
    { rootMargin: '10% 0px 10% 0px' },
  );
  for (const a of adegan) io.observe(a.el);
  const hero = document.querySelector('.pembuka');
  if (hero) new IntersectionObserver((es) => root.classList.toggle('diam', !es[0]?.isIntersecting)).observe(hero);
  addEventListener('scroll', wake, { passive: true });
  addEventListener('pointermove', wake, { passive: true });
}
