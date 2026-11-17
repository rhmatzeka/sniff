// Adegan komik layar penuh, mengalir alami. Satu loop rAF: progres gulir yang dihaluskan (lerp) menggeser
// tiap lapisan dengan kedalaman berbeda, menjalankan zoom menembus dan tinta antar adegan, parallax pointer
// (atau ayun pelan di layar sentuh), gerak ambient, dan interaksi tahan & geser di bab 4.
// Hanya bagian yang terlihat diproses; geometri dihitung sekali (bukan tiap frame).
const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
const root = document.documentElement;
const n = (v: string | undefined): number => Number(v ?? 0);
const clamp = (v: number, lo = 0, hi = 1): number => (v < lo ? lo : v > hi ? hi : v);

interface Lap { el: HTMLElement; d: number; x: number; ax: number; per: number; rot: number; rper: number; fl: number; fper: number; pulse: number; grab: boolean; pz: number; lamp: boolean; rise: number }
interface Adegan { el: HTMLElement; top: number; h: number; kol: HTMLElement; lap: Lap[]; drift: { el: HTMLElement; d: number; dx: number }[]; key: boolean; pull: boolean; spl: HTMLElement | null; sp: number; vis: boolean }

const adegan: Adegan[] = [...document.querySelectorAll<HTMLElement>('.adegan')].map((el) => ({
  el, top: 0, h: 0,
  kol: el.querySelector<HTMLElement>('.kolase') as HTMLElement,
  lap: [...el.querySelectorAll<HTMLElement>('.ly')].map((l) => ({ el: l, d: n(l.dataset['d']), x: n(l.dataset['x']), ax: n(l.dataset['ax']), per: n(l.dataset['per']), rot: n(l.dataset['rot']), rper: n(l.dataset['rper']), fl: n(l.dataset['fl']), fper: n(l.dataset['fper']), pulse: n(l.dataset['pulse']), grab: l.dataset['grab'] === '1', pz: n(l.dataset['pz']), lamp: l.dataset['lamp'] === '1', rise: n(l.dataset['rise']) })),
  drift: [...el.querySelectorAll<HTMLElement>('.drift')].map((d) => ({ el: d, d: n(d.dataset['d']), dx: n(d.dataset['dx']) })),
  key: el.dataset['key'] === '1',
  pull: el.dataset['pull'] === '1',
  spl: el.dataset['splotch'] === '1' ? el.querySelector<HTMLElement>('.panel-k.besar .isi') : null,
  sp: 0, vis: false,
}));
interface Pin { a: Adegan; pin: HTMLElement; wrap: HTMLElement; ink: HTMLElement | null; mark: HTMLElement | null; hostD: number; hostLy: boolean; K: number; dx: number; dy: number; H: number; kh: number; zs: number; zend: number }
const pins: Pin[] = adegan.filter((a) => a.el.classList.contains('zs')).map((a) => {
  const mark = a.el.querySelector<HTMLElement>('.zmark');
  const host = mark?.parentElement ?? null;
  const hd = host ? n(host.dataset['d']) : 0;
  return { a, pin: a.el.querySelector<HTMLElement>('.zpin') as HTMLElement, wrap: a.el.querySelector<HTMLElement>('.zwrap') as HTMLElement, ink: a.el.querySelector<HTMLElement>('.tinta-k'), mark, hostD: hd, hostLy: !!host?.classList.contains('ly'), K: 8, dx: 0, dy: 0, H: 0, kh: 0, zs: 0, zend: n(a.el.dataset['zend']) || 0.72 };
});
function offsetIn(el: HTMLElement, anc: HTMLElement): [number, number] {
  let x = 0, y = 0, e: HTMLElement | null = el;
  while (e && e !== anc) { x += e.offsetLeft; y += e.offsetTop; e = e.offsetParent as HTMLElement | null; }
  return [x, y];
}

let VW = innerWidth, VH = innerHeight;
function ukur(): void {
  VW = innerWidth; VH = innerHeight;
  const vw = VW, vh = VH;
  for (const a of adegan) { const r = a.el.getBoundingClientRect(); a.top = r.top + scrollY; a.h = r.height; }
  for (const q of pins) {
    q.H = q.pin.offsetHeight;
    q.kh = q.a.kol.offsetHeight;
    if (!q.mark) continue;
    const host = q.mark.parentElement as HTMLElement;
    const [hx, hy] = offsetIn(host, q.wrap);
    let lx = (parseFloat(q.mark.style.left) / 100) * host.offsetWidth;
    let lyy = (parseFloat(q.mark.style.top) / 100) * host.offsetHeight;
    const pz = n(host.dataset['pz']);
    if (pz) {
      const og = (host.style.transformOrigin || '50% 50%').split(' ').map((v) => parseFloat(v) / 100);
      const sc = 1 + pz * 0.65;
      const ox0 = (og[0] ?? 0.5) * host.offsetWidth, oy0 = (og[1] ?? 0.5) * host.offsetHeight;
      lx = ox0 + (lx - ox0) * sc;
      lyy = oy0 + (lyy - oy0) * sc;
    }
    const mx = hx + lx;
    const my = hy + lyy;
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
    const pq = pins.find((x) => x.a === a);
    const p = (sy + vh - a.top) / ((pq ? (pq.mark ? pq.kh : pq.H - vh) : a.h) + vh);
    delta += Math.abs(p - a.sp);
    a.sp += (p - a.sp) * k;
    const s = clamp(a.sp, -0.1, 1.1) - 0.5;
    const g = desk ? 1 : 0.55;
    const ep = ease(clamp((p - 0.05) / 0.5));
    for (const l of a.lap) {
      const x = px * l.x * 14 * g + (l.grab ? gx : 0);
      const y = s * l.d * 12 * g + py * l.x * 7 * g + (l.grab ? gy / 8 : 0) + (a.pull && l.rise ? (1 - ep) * l.rise : 0);
      const sc = (1 + l.pz * (clamp(a.sp, 0, 1.1) - 0.45)) * (a.pull && l.lamp ? Math.max(0.02, ep) : 1);
      l.el.style.transform = `translate3d(${x.toFixed(1)}px,${y.toFixed(2)}%,0) scale(${sc.toFixed(3)})`;
    }
    for (const d of a.drift) {
      const dy = s * d.d * vh * (desk ? 0.4 : 0.08);
      const ex = d.dx * (1 - ease(clamp(p / 0.45))) * VW * 0.5;
      d.el.style.transform = `translate3d(${(px * d.d * 5 + ex).toFixed(1)}px,${dy.toFixed(1)}px,0)`;
    }
    {
      const ek = ease(clamp(p / 0.5));
      const th = a.key ? 30 * (1 - ek) : 0;
      const ks = (a.key ? 0.9 + 0.1 * ek : 1) * (a.pull ? 1 + 0.65 * (1 - ek) : 1);
      a.kol.style.transform = `perspective(${a.key ? 900 : 1400}px) rotateX(${(th - (desk ? py * 1.6 : 0)).toFixed(2)}deg) rotateY(${(desk ? px * 1.6 : 0).toFixed(2)}deg) scale(${ks.toFixed(3)})`;
    }
    if (a.el.classList.contains('a4')) trig('ch', p > 0.3, p < 0.1, ['chirp']);
    if (a.el.classList.contains('a5')) trig('st', p > 0.45, p < 0.2, ['thud']);
    if (a.spl) a.spl.style.setProperty('--ms', (30 + 300 * ease(clamp(p / 0.55))).toFixed(1));
  }
  for (const q of pins) {
    if (!q.a.vis || !q.mark) continue;
    const start = q.kh * 0.55;
    const zp = clamp((sy - q.a.top - start) / Math.max(1, q.H - vh - start));
    delta += Math.abs(zp - q.zs);
    q.zs += (zp - q.zs) * k;
    const nm = q.a.el.className.match(/a(\d)/)?.[1] ?? '0';
    const zoom = q.zs > 0.04;
    if (zoom !== q.a.el.classList.contains('zoom')) q.a.el.classList.toggle('zoom', zoom);
    trig('z' + nm, q.zs > 0.06, q.zs < 0.02, nm === '1' ? ['phone', 'whoosh'] : nm === '3' ? ['glitch', 'whoosh'] : ['whoosh']);
    trig('i' + nm, q.zs > 0.7, q.zs < 0.55, nm === '2' ? [] : ['whoosh']);
    const z = clamp(q.zs / q.zend);
    const e = Math.pow(z, 2.0);
    const sc = 1 + (q.K - 1) * e;
    const m = ease(z);
    q.wrap.style.transform = `translate3d(${(q.dx * m).toFixed(1)}px,${(q.dy * m).toFixed(1)}px,0) scale(${sc.toFixed(3)})`;
    if (q.ink) q.ink.style.transform = `translate3d(0,${((1 - Math.pow(ease(clamp((q.zs - 0.66) / 0.32)), 2)) * 100).toFixed(2)}%,0)`;
  }
  idle = delta < 0.0008 ? idle + 1 : 0;
  anyVis = any && idle < 12;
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
  // gambar adegan berikutnya dimuat + didekode sebelum tiba (tanpa kedip saat masuk)
  const near = new IntersectionObserver((es) => {
    for (const e of es) {
      if (!e.isIntersecting) continue;
      near.unobserve(e.target);
      for (const im of e.target.querySelectorAll<HTMLImageElement>('img')) { im.decode().catch(() => {}); }
    }
  }, { rootMargin: '150% 0px 150% 0px' });
  for (const a of adegan) near.observe(a.el);
  const hero = document.querySelector('.pembuka');
  const latar = document.querySelector<HTMLElement>('.latar');
  if (hero) new IntersectionObserver((es) => root.classList.toggle('diam', !es[0]?.isIntersecting)).observe(hero);
  const kabutEl = document.querySelector<HTMLElement>('.kabut');
  const intiEl = document.querySelector<HTMLElement>('.inti');
  const geserLatar = (): void => {
    const f = clamp(scrollY / Math.max(1, VH));
    if (latar) latar.style.transform = `scaleX(${(1 - 0.02 * f).toFixed(4)})`;
    if (kabutEl) kabutEl.style.transform = `scale(1,${(1 + 1.0 * f).toFixed(3)})`;
    if (intiEl) intiEl.style.transform = `translate3d(0,${(f * VH * 0.4).toFixed(0)}px,0)`;
  };
  addEventListener('scroll', scenePos, { passive: true });
  addEventListener('scroll', geserLatar, { passive: true });
  geserLatar();
  addEventListener('scroll', wake, { passive: true });
  addEventListener('pointermove', wake, { passive: true });
}
