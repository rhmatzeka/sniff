export const INK = '#141414', OCHRE = '#A68A5B', RED = '#9E1B1B', CHAR = '#222';
let S = 1;
export const seed = (n) => { S = n; };
export const rnd = () => { S = (S * 1664525 + 1013904223) >>> 0; return S / 4294967296; };
const vn = (x, s) => { const f = (k) => { const v = Math.sin(k * 127.1 + s * 311.7) * 43758.5453; return v - Math.floor(v); }; const i = Math.floor(x), t = x - i, u = t * t * (3 - 2 * t); return f(i) * (1 - u) + f(i + 1) * u; };
const R = (n) => Math.round(n);
export let INKW = 1; // pengali tebal kontur (gaya halus)
export const setInkW = (v) => { INKW = v; };
export function cr(pts, closed = false, step = 11) {
  const N = pts.length, out = [];
  const g = (i) => (closed ? pts[((i % N) + N) % N] : pts[Math.max(0, Math.min(N - 1, i))]);
  const segs = closed ? N : N - 1;
  for (let i = 0; i < segs; i++) {
    const [p0, p1, p2, p3] = [g(i - 1), g(i), g(i + 1), g(i + 2)];
    const len = Math.hypot(p2[0] - p1[0], p2[1] - p1[1]);
    const n = Math.max(2, Math.ceil(len / step));
    for (let k = 0; k < n; k++) {
      const t = k / n, t2 = t * t, t3 = t2 * t;
      const f = (a, b, c, d) => 0.5 * (2 * b + (-a + c) * t + (2 * a - 5 * b + 4 * c - d) * t2 + (-a + 3 * b - 3 * c + d) * t3);
      out.push([f(p0[0], p1[0], p2[0], p3[0]), f(p0[1], p1[1], p2[1], p3[1])]);
    }
  }
  if (!closed) out.push(pts[N - 1]);
  return out;
}
export function lin(pts, closed = false, step = 18) {
  const N = pts.length, out = [], segs = closed ? N : N - 1;
  for (let i = 0; i < segs; i++) {
    const a = pts[i], b = pts[(i + 1) % N];
    const n = Math.max(1, Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1]) / step));
    for (let k = 0; k < n; k++) out.push([a[0] + ((b[0] - a[0]) * k) / n, a[1] + ((b[1] - a[1]) * k) / n]);
  }
  if (!closed) out.push(pts[N - 1]);
  return out;
}
const dense = (pts, closed, sharp, step) => (sharp ? lin(pts, closed, step ?? 16) : cr(pts, closed, step ?? 12));
const poly = (p) => 'M' + p.map(([x, y]) => R(x) + ' ' + R(y)).join('L') + 'Z';
// siluet terisi
export const shape = (pts, o = {}) => poly(dense(pts, true, o.sharp, o.step));
// kontur tinta dengan tebal berubah (tebal di sisi bayangan, runcing di ujung)
export function ink(pts, o = {}) {
  const { w = 5, closed = false, sharp = false, taper = 0.7, wob = 0.35, sd = 1, L = [0.6, 0.8], step } = o;
  const d = dense(pts, closed, sharp, step);
  const n = d.length;
  let area = 0;
  if (closed) for (let i = 0; i < n; i++) { const a = d[i], b = d[(i + 1) % n]; area += a[0] * b[1] - b[0] * a[1]; }
  const sgn = area > 0 ? 1 : -1;
  const A = [], B = [];
  for (let i = 0; i < n; i++) {
    const p = d[i], a = d[closed ? (i - 1 + n) % n : Math.max(0, i - 1)], b = d[closed ? (i + 1) % n : Math.min(n - 1, i + 1)];
    let tx = b[0] - a[0], ty = b[1] - a[1]; const l = Math.hypot(tx, ty) || 1; tx /= l; ty /= l;
    const nx = ty * sgn, ny = -tx * sgn; // normal keluar (tutup)
    const t = i / Math.max(1, n - 1);
    const prof = closed ? 1 : 1 - taper + taper * Math.pow(Math.sin(Math.PI * t), 0.55);
    const side = closed ? 1 + 0.65 * (nx * L[0] + ny * L[1]) : 1;
    const h = ((w * INKW) / 2) * prof * side * (1 + wob * (vn(i * 0.4, sd) - 0.5) * 2);
    A.push([p[0] + nx * h, p[1] + ny * h]);
    B.push([p[0] - nx * h, p[1] - ny * h]);
  }
  if (closed) return poly(A) + poly(B);
  return 'M' + A.concat(B.reverse()).map(([x, y]) => R(x) + ' ' + R(y)).join('L') + 'Z';
}
export const P = (d, fill = INK, extra = '') => `<path d="${d}" fill="${fill}"${extra}/>`;
export const outlineP = (pts, o) => P(ink(pts, o), INK, o && o.closed ? ' fill-rule="evenodd"' : '');
// awan (tepi bergelombang)
export function cloudPts(cx, cy, rx, ry, sd = 1, k = 9, flat = 0.55) {
  const out = [];
  const ph = sd * 1.7;
  const n = k * 6;
  for (let i = 0; i < n; i++) {
    const a = (i / n) * Math.PI * 2;
    const r = 1 + 0.2 * Math.abs(Math.sin((k * a) / 2 + ph)) + 0.08 * Math.sin(a * 3 + sd);
    let y = Math.sin(a) * ry * r;
    if (y > 0) y *= flat;
    out.push([cx + Math.cos(a) * rx * r, cy + y]);
  }
  return out;
}
export const cloud = (cx, cy, rx, ry, sd, k, flat) => poly(cloudPts(cx, cy, rx, ry, sd, k, flat));
// garis kecepatan: garis runcing
export function speed(x1, y1, x2, y2, w = 3) {
  const p = [[x1, y1], [(x1 + x2) / 2, (y1 + y2) / 2], [x2, y2]];
  return P(ink(p, { w, taper: 1, wob: 0.2, sharp: true, step: 40 }));
}
export const defs = (extra = '') => `<defs>
<pattern id="h" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(-38)"><rect width="6" height="1.5" fill="${INK}"/></pattern>
<pattern id="hd" width="4.5" height="4.5" patternUnits="userSpaceOnUse" patternTransform="rotate(-38)"><rect width="4.5" height="2.2" fill="${INK}"/></pattern>
<pattern id="hx" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(52)"><rect width="6" height="1.3" fill="${INK}"/></pattern>
<pattern id="hw" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(-38)"><rect width="7" height="1.4" fill="#fff"/></pattern>
<pattern id="hv" width="6" height="6" patternUnits="userSpaceOnUse"><rect width="1.4" height="6" fill="${INK}"/></pattern>
<pattern id="hf" width="3.4" height="3.4" patternUnits="userSpaceOnUse" patternTransform="rotate(-38)"><rect width="3.4" height=".9" fill="${INK}"/></pattern>
<pattern id="hdf" width="2.6" height="2.6" patternUnits="userSpaceOnUse" patternTransform="rotate(-38)"><rect width="2.6" height="1.25" fill="${INK}"/></pattern>
<pattern id="hxf" width="3.4" height="3.4" patternUnits="userSpaceOnUse" patternTransform="rotate(52)"><rect width="3.4" height=".8" fill="${INK}"/></pattern>
<pattern id="dt" width="7" height="7" patternUnits="userSpaceOnUse"><circle cx="2" cy="2" r="1.3" fill="${INK}"/></pattern>
${extra}</defs>`;
export const svg = (w, h, body, extra = '') => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}">${defs(extra)}${body}</svg>`;
export const clip = (id, d) => `<clipPath id="${id}"><path d="${d}"/></clipPath>`;
export const svgv = (vb, w, h, body, extra = '') => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${vb}" width="${w}" height="${h}">${defs(extra)}${body}</svg>`;
export const rr = (x, y, w, h, r = 12) => [[x + r, y], [x + w - r, y], [x + w, y + r], [x + w, y + h - r], [x + w - r, y + h], [x + r, y + h], [x, y + h - r], [x, y + r]];
export const box = (x, y, w, h) => [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
// kotak berisi + kontur tinta
export const solid = (pts, fill, o = {}) => P(shape(pts, o), fill) + P(ink(pts, { closed: true, sharp: true, ...o }), INK, ' fill-rule="evenodd"');
