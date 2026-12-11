import { sedangGulir } from './scroll-active';
// Aula Bab 5 hidup (meniru santionispirits): gambar aula merah-hitam digambar ulang di GPU.
//  - Tinta "mendidih": tepi garis bergetar patah-patah ~10 kali/dtk (warp noise berlangkah) seperti animasi gambar tangan
//  - Bayangan hitam di lantai merayap dan bergolak (warp noise mengalir, kuat di area gelap lantai, ubin merah stabil)
//  - Mouse: tiap titik digeser sesuai kedalamannya (jarak dari titik hilang lorong): pilar dan lantai dekat
//    bergeser jauh, dinding ujung + altar + lampu hampir diam, jadi terasa seperti kamera menoleh
// Gambar diperbesar sedikit di sekitar titik hilang (ruang untuk geser) sehingga lampu DOM tetap pas di altar.
// Digambar hanya saat terlihat: 30 fps untuk tinta, tiap frame saat mouse bergerak. Tanpa WebGL / reduced-motion:
// <img> aula di bawahnya tetap tampil.
const VS = `#version 300 es
in vec2 p; void main(){ gl_Position = vec4(p, 0.0, 1.0); }`;
const FS = `#version 300 es
precision highp float;
uniform sampler2D uImg;
uniform vec2 uUkuran;   // piksel kanvas
uniform vec2 uTexel;    // 1 / ukuran gambar
uniform float uT;       // detik (mengalir)
uniform float uTb;      // detik berlangkah (didih)
uniform vec2 uPtr;      // pointer -1..1 (diperhalus)
uniform float uHp;
out vec4 o;
const vec2 VP = vec2(0.5, 0.62);   // titik hilang = altar
const float ZOOM = 0.95;            // 5% ruang geser di tepi
float hash(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p){
  vec2 i = floor(p), f = fract(p), u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
void main(){
  vec2 uv = vec2(gl_FragCoord.x, uUkuran.y - gl_FragCoord.y) / uUkuran;
  // kedalaman lorong: 0 di titik hilang (jauh), 1 di tepi kiri/kanan dan dasar (dekat)
  vec2 d = uv - VP;
  float dekat = max(abs(d.x) * 2.0, d.y > 0.0 ? d.y / (1.0 - VP.y) : -d.y / VP.y * 0.75);
  dekat = smoothstep(0.04, 1.0, dekat);
  dekat *= dekat;
  vec2 g = VP + (uv - VP) * ZOOM - uPtr * dekat * vec2(0.034, 0.018);
  // lantai (di bawah altar) mendapat rayapan bayangan yang lebih kuat
  float lantai = smoothstep(VP.y + 0.03, VP.y + 0.16, uv.y);
  vec2 w1 = vec2(noise(g * vec2(46.0, 20.0) + uTb * vec2(3.1, 1.7)), noise(g * vec2(46.0, 20.0) + vec2(7.3, 2.9) - uTb * vec2(2.3, 3.7))) - 0.5;
  vec2 w2 = vec2(noise(g * vec2(7.0, 11.0) + uT * vec2(0.55, 0.16)), noise(g * vec2(7.0, 11.0) + vec2(3.7, 8.1) + uT * vec2(-0.45, 0.27))) - 0.5;
  // gumpal bayangan lantai: dua skala yang mengalir berlawanan (bergolak, bukan sekadar bergeser)
  vec2 w3 = vec2(noise(g * vec2(19.0, 30.0) - uT * vec2(0.9, 0.35)), noise(g * vec2(19.0, 30.0) + vec2(1.9, 6.4) + uT * vec2(0.7, -0.5))) - 0.5;
  // rayapan kuat hanya di area gelap (bayangan / gumpalan tinta hitam), ubin merah cukup bergetar halus
  float gelap = 0.0;
  for (int i = 0; i < 5; i++) {
    vec2 o5 = i == 0 ? vec2(0.0) : vec2(i < 3 ? (i == 1 ? -9.0 : 9.0) : 0.0, i >= 3 ? (i == 3 ? -9.0 : 9.0) : 0.0);
    gelap += 1.0 - smoothstep(0.18, 0.55, texture(uImg, g + o5 * uTexel).r);
  }
  gelap = smoothstep(0.3, 0.85, gelap / 5.0);
  vec2 geser = w1 * mix(3.4, 4.2, lantai) + (w2 * 52.0 + w3 * 16.0) * lantai * mix(0.15, 1.0, gelap);
  o = vec4(texture(uImg, g + geser * uTexel).rgb, 1.0);
}`;

function siapkan(kv: HTMLCanvasElement): void {
  const src = kv.dataset['aula'];
  if (!src) return;
  const gl = kv.getContext('webgl2', { antialias: false, alpha: false, depth: false, stencil: false, premultipliedAlpha: false });
  if (!gl) return;
  const sh = (t: number, s: string): WebGLShader => { const x = gl.createShader(t)!; gl.shaderSource(x, s); gl.compileShader(x); return x; };
  const pr = gl.createProgram()!;
  gl.attachShader(pr, sh(gl.VERTEX_SHADER, VS)); gl.attachShader(pr, sh(gl.FRAGMENT_SHADER, FS));
  gl.bindAttribLocation(pr, 0, 'p');
  gl.linkProgram(pr);
  if (!gl.getProgramParameter(pr, gl.LINK_STATUS)) return;
  gl.useProgram(pr);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  const U = (k: string): WebGLUniformLocation | null => gl.getUniformLocation(pr, k);
  const uUkuran = U('uUkuran'), uTexel = U('uTexel'), uT = U('uT'), uTb = U('uTb'), uPtr = U('uPtr'), uHp = U('uHp');
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const tex = gl.createTexture();
  let siap = false;

  const ukur = (): void => {
    const w = kv.clientWidth, h = kv.clientHeight;
    if (!w || !h) return;
    // kerapatan dibatasi (~2,2 juta piksel, HP ~0,55 juta: GPU HP jauh lebih lemah dan garis tinta memang lunak):
    // kanvas setinggi panggung aula (lebih besar dari layar)
    const q = Math.min(devicePixelRatio || 1, 1.5, Math.sqrt((innerWidth < 700 ? 0.55e6 : 2.2e6) / (w * h)));
    const W = Math.round(w * q), H = Math.round(h * q);
    if (kv.width !== W || kv.height !== H) { kv.width = W; kv.height = H; }
    gl.viewport(0, 0, W, H);
    gl.uniform2f(uUkuran, W, H); gl.uniform1f(uHp, w < 700 ? 1 : 0);
  };
  let px = 0, py = 0, tx = 0, ty = 0;
  const t0 = performance.now();
  const gambar = (now: number): void => {
    if (!siap) return;
    const t = reduce ? 0 : (now - t0) / 1000;
    gl.uniform1f(uT, t); gl.uniform1f(uTb, Math.floor(t * 10) / 10);
    gl.uniform2f(uPtr, px, py);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };

  const img = new Image();
  img.decoding = 'async';
  img.onload = () => {
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, img);
    gl.uniform2f(uTexel, 1 / img.naturalWidth, 1 / img.naturalHeight);
    siap = true;
    ukur(); gambar(performance.now());
    kv.classList.add('siap');
    mulai();
  };
  img.src = src;
  new ResizeObserver(() => { ukur(); gambar(performance.now()); }).observe(kv);

  // 30 fps untuk tinta (layar sentuh 10 fps = tepat laju didihnya yang memang berlangkah 10x/dtk; aula ini kanvas
  // terberat di GPU HP); tiap frame selama pointer masih menuju targetnya
  const JEDA = matchMedia('(pointer: coarse)').matches ? 99 : 32;
  let tampak = false, jalan = false, raf = 0, lalu = 0;
  const frame = (now: number): void => {
    if (!tampak || document.hidden || reduce) { jalan = false; return; }
    const gerak = Math.abs(tx - px) + Math.abs(ty - py) > 0.0015;
    if (gerak) { px += (tx - px) * 0.08; py += (ty - py) * 0.08; }
    if (gerak || (!sedangGulir() && now - lalu > JEDA)) { lalu = now; gambar(now); }
    raf = requestAnimationFrame(frame);
  };
  const mulai = (): void => { if (!jalan && tampak && siap && !reduce && !document.hidden) { jalan = true; raf = requestAnimationFrame(frame); } };
  new IntersectionObserver(([e]) => {
    tampak = !!e?.isIntersecting;
    if (!tampak) { cancelAnimationFrame(raf); jalan = false; } else mulai();
  }).observe(kv);
  document.addEventListener('visibilitychange', mulai);
  if (matchMedia('(pointer: fine)').matches && !reduce) {
    addEventListener('pointermove', (e) => { tx = (e.clientX / innerWidth) * 2 - 1; ty = (e.clientY / innerHeight) * 2 - 1; }, { passive: true });
  }
}

export function hidupkanAulaGL(): void {
  document.querySelectorAll<HTMLCanvasElement>('canvas[data-aula]').forEach(siapkan);
}
