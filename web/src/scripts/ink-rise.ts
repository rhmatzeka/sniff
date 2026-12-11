import { gulirY } from './scroll-y';
import { sedangGulir } from './scroll-active';
// Peralihan Bab 4 -> Bab 5 (meniru santionispirits): dari kertas, tinta garis vertikal bergelombang naik makin
// rapat sampai hitam pekat. Medan = gradien atas->bawah + gumpalan noise memanjang, dirender sebagai layar garis
// (line-screen) seperti cetakan cukilan. HIDUP: gelombang garis mengalir ke atas, gumpalan asap tinta naik pelan,
// coretan putus-putus merambat naik (gerak kontinu halus, tanpa kedip).
// Kanvas seukuran layar menempel (sticky) di dalam bloknya; medan dihitung dalam koordinat blok (geser = posisi
// kanvas di blok), jadi gambar tetap "menempel" ke halaman walau kanvasnya diam. Hanya digambar saat terlihat.
// Tanpa WebGL2: gradien CSS di wadah (.vn-tinta) tetap tampil. Reduced-motion: diam, digambar ulang saat gulir.
const VS = `#version 300 es
in vec2 p; void main(){ gl_Position = vec4(p, 0.0, 1.0); }`;
const NOISE = `
float hash(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p){
  vec2 i = floor(p), f = fract(p), u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}`;
// Tahap 1 (tekstur kecil, 1 texel = K px CSS): medan frekuensi rendah yang mahal (dua fbm) -> r = gumpalan, g = rincian.
const K = 6;
const FS_MEDAN = `#version 300 es
precision highp float;
uniform vec2 uTex;      // ukuran tekstur medan
uniform float uGeser, uT, uHp;
out vec4 o;
${NOISE}
float fbm(vec2 p){ float s = 0.0, a = 0.5; for (int i = 0; i < 4; i++){ s += a * noise(p); p = p * 2.03 + 17.1; a *= 0.5; } return s; }
void main(){
  vec2 px = vec2(gl_FragCoord.x, uTex.y - gl_FragCoord.y) * ${K}.0;
  float by = px.y + uGeser, sk = mix(1.0, 0.55, uHp), t = uT;
  // gumpalan asap tinta naik pelan + rincian yang mendidih sedikit lebih cepat
  float n = fbm(vec2(px.x / (210.0 * sk) + t * 0.012, (by + t * 16.0) / (300.0 * sk)));
  float n2 = fbm(vec2(px.x / (60.0 * sk), (by + t * 26.0) / (170.0 * sk)) + 7.3);
  o = vec4(n, n2, 0.0, 1.0);
}`;
// Tahap 2 (resolusi penuh, murah): layar garis vertikal dari medan.
const FS = `#version 300 es
precision highp float;
uniform sampler2D uMedan;
uniform vec2 uTex;      // ukuran tekstur medan
uniform vec2 uUkuran;   // piksel kanvas
uniform float uSkala;   // piksel kanvas per px CSS
uniform float uGeser;   // posisi atas kanvas di dalam blok (px CSS)
uniform float uBlok;    // tinggi blok (px CSS)
uniform float uT;       // detik
uniform float uHp;      // 1 = layar sempit (garis lebih rapat)
uniform float uMulai;   // 0 = mulai dari kertas bersih; >0 = mulai di tengah peralihan (garis putih di atas hitam)
uniform float uTembus;  // 1 = "kertas" bening: adegan di bawah kanvas terlihat di sela garis tinta
out vec4 o;
${NOISE}
void main(){
  vec2 px = vec2(gl_FragCoord.x, uUkuran.y - gl_FragCoord.y) / uSkala;   // px CSS dari kiri atas kanvas
  vec2 m = texture(uMedan, vec2(px.x, uTex.y * ${K}.0 - px.y) / (uTex * ${K}.0)).rg;
  float n = m.r, n2 = m.g;
  float by = px.y + uGeser;                                                // px CSS dari atas blok
  float y = uMulai + by / uBlok * (1.0 - uMulai);                         // 0 kertas .. 1 hitam
  float t = uT;
  // medan kontras tinggi: kertas bersih atau hitam pekat, garis hanya di pita peralihan
  float f = (y - 0.52) * 3.2 + (n - 0.5) * 2.6 + (n2 - 0.5) * 0.8;
  float gelap = smoothstep(-0.75, 0.75, f);
  // garis vertikal tebal, gelombangnya mengalir ke atas
  float P = mix(11.0, 6.0, uHp);
  float xx = px.x + P * 0.3 * sin(by / 26.0 + t * 1.7 + px.x / 211.0) + (n2 - 0.5) * P * 2.4;
  float lajur = floor(xx / P);
  float garis = 0.5 + 0.5 * cos(6.2831853 * xx / P);
  // garis putus-putus per lajur, potongannya merambat naik
  float putus = noise(vec2(lajur * 3.1, (by + t * 34.0) / 30.0));
  gelap += (putus - 0.5) * 0.9 * gelap * (1.0 - gelap);
  // tepi atas bersih (menyambung kertas Bab 4)
  gelap *= smoothstep(0.03, 0.2, y);
  // garis setipis rambut jadi abu-abu samar: dibuang, garis mulai dari tebal minimum
  gelap *= step(0.16, gelap);
  // coretan lepas jarang tepat di atas gumpalan, panjang acak, ikut naik
  float sel = (by + t * 44.0) / 26.0 + fract(lajur * 0.618034) * 7.0;   // fase acak per lajur: tidak berbaris
  float acak = hash(vec2(lajur, floor(sel)));
  float lepas = step(0.975, acak) * step(fract(sel), 0.3 + 0.6 * fract(acak * 37.0))
              * step(-2.1, f) * step(0.1, y);
  gelap = max(gelap, lepas * 0.55);
  // dasar pekat bergumpal (menyambung atap aula yang hitam)
  gelap = max(gelap, smoothstep(0.8, 0.9, y + (n - 0.5) * 0.22) * 2.0);
  gelap = max(gelap, step(0.985, y) * 2.0);
  float d = gelap - garis - 0.05;   // gelap 0 = kertas bersih
  // lebar antialias dari pola garisnya saja: lompatan medan (ambang, coretan) tidak boleh melebarkan tepi jadi abu-abu
  float w = max(fwidth(garis) * 0.7, 1e-3);
  // medan 0 = kertas bersih mutlak (tanpa sisa antialias abu-abu di pusat garis)
  float a = smoothstep(-w, w, d) * step(1e-3, gelap);
  vec3 kertas = vec3(239.0, 237.0, 230.0) / 255.0, tinta = vec3(20.0, 17.0, 16.0) / 255.0;
  o = uTembus > 0.5 ? vec4(tinta * a, a) : vec4(mix(kertas, tinta, a), 1.0);   // tembus: alfa premultiplied
}`;

function siapkan(kv: HTMLCanvasElement): void {
  const blok = kv.parentElement;
  if (!blok) return;
  const tembus = kv.dataset['tembus'] !== undefined;
  const gl = kv.getContext('webgl2', { antialias: false, alpha: tembus, premultipliedAlpha: true, depth: false, stencil: false });
  if (!gl) return;
  const sh = (t: number, s: string): WebGLShader => { const x = gl.createShader(t)!; gl.shaderSource(x, s); gl.compileShader(x); return x; };
  const program = (fs: string): WebGLProgram | null => {
    const pr = gl.createProgram()!;
    gl.attachShader(pr, sh(gl.VERTEX_SHADER, VS)); gl.attachShader(pr, sh(gl.FRAGMENT_SHADER, fs));
    gl.bindAttribLocation(pr, 0, 'p');
    gl.linkProgram(pr);
    return gl.getProgramParameter(pr, gl.LINK_STATUS) ? pr : null;
  };
  const prM = program(FS_MEDAN), prG = program(FS);
  if (!prM || !prG) return;
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  const um = (k: string): WebGLUniformLocation | null => gl.getUniformLocation(prM, k);
  const ug = (k: string): WebGLUniformLocation | null => gl.getUniformLocation(prG, k);
  const mG = um('uGeser'), mT = um('uT'), gG = ug('uGeser'), gT = ug('uT');
  // tekstur medan (render target kecil)
  const tex = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, tex);
  for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]] as const) gl.texParameteri(gl.TEXTURE_2D, k, v);
  const fb = gl.createFramebuffer();
  let texW = 1, texH = 1;
  const sentuh = matchMedia('(pointer: coarse)').matches;
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;

  // geometri di-cache (diukur ulang hanya saat ukuran berubah): per frame tidak ada pembacaan layout
  let atasBlok = 0, tinggiBlok = 1, tinggiKv = 1, lebar = 1;
  const ukur = (): void => {
    const r = blok.getBoundingClientRect();
    atasBlok = r.top + scrollY; tinggiBlok = r.height;
    lebar = kv.clientWidth; tinggiKv = kv.clientHeight;
    if (!lebar || !tinggiKv) return;
    // kerapatan piksel dibatasi (maks 1,5x dan ~2,6 juta piksel): digambar tiap frame
    // layar sentuh: maks 1x (GPU HP lemah; kanvas ini digambar tiap frame selama terlihat)
    const s = Math.min(devicePixelRatio || 1, sentuh ? 1 : 1.5, Math.sqrt(2.6e6 / (lebar * tinggiKv)));
    const w = Math.round(lebar * s), h = Math.round(tinggiKv * s);
    if (kv.width !== w || kv.height !== h) { kv.width = w; kv.height = h; }
    texW = Math.ceil(lebar / K); texH = Math.ceil(tinggiKv / K);
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, texW, texH, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    const hp = lebar < 700 ? 1 : 0;
    gl.useProgram(prM);
    gl.uniform2f(um('uTex'), texW, texH); gl.uniform1f(um('uHp'), hp);
    gl.useProgram(prG);
    gl.uniform1i(ug('uMedan'), 0);
    gl.uniform2f(ug('uTex'), texW, texH); gl.uniform2f(ug('uUkuran'), w, h); gl.uniform1f(ug('uSkala'), w / lebar);
    gl.uniform1f(ug('uBlok'), tinggiBlok); gl.uniform1f(ug('uHp'), hp);
    gl.uniform1f(ug('uMulai'), Number(kv.dataset['mulai'] ?? 0));
    gl.uniform1f(ug('uTembus'), tembus ? 1 : 0);
    kv.classList.add('siap');
  };
  const t0 = performance.now();
  const geserKini = (): number => Math.min(Math.max(gulirY() - atasBlok, 0), Math.max(0, tinggiBlok - tinggiKv));
  let geserLalu = -1;
  const gambar = (): void => {
    // posisi kanvas sticky di dalam blok = seberapa jauh blok sudah lewat atas layar, dibatasi tinggi blok
    const geser = geserKini();
    const t = reduce ? 0 : (performance.now() - t0) / 1000;
    // tahap 1: medan ke tekstur kecil
    gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
    gl.viewport(0, 0, texW, texH);
    gl.useProgram(prM);
    gl.uniform1f(mG, geser); gl.uniform1f(mT, t);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    // tahap 2: garis resolusi penuh ke layar
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, kv.width, kv.height);
    gl.useProgram(prG);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.uniform1f(gG, geser); gl.uniform1f(gT, t);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
  let jalan = false, raf = 0;
  // data-fps: kanvas yang tidak menempel (tidak perlu ikut gulir) cukup digambar pada laju itu
  const jeda = 1000 / Math.min(Number(kv.dataset['fps'] ?? 1000), sentuh && kv.dataset['fps'] ? 20 : 1000);
  let lalu = 0;
  // HP sedang digulir (scroll-active.ts): hanya digambar kalau posisinya ikut bergeser gulir (kanvas menempel);
  // golakan waktu menunggu sampai gulir berhenti
  const loop = (now: number): void => {
    if (!jalan) return;
    if (now - lalu >= jeda - 1) {
      const g = geserKini();
      if (!sedangGulir() || g !== geserLalu) { lalu = now; geserLalu = g; gambar(); }
    }
    raf = requestAnimationFrame(loop);
  };
  const ro = new ResizeObserver(() => { ukur(); gambar(); });
  ro.observe(kv); ro.observe(document.body);
  new IntersectionObserver(([e]) => {
    jalan = !!e?.isIntersecting;
    cancelAnimationFrame(raf);
    if (jalan && !reduce) raf = requestAnimationFrame(loop);
  }).observe(blok);
  if (reduce) addEventListener('scroll', () => { if (jalan) requestAnimationFrame(gambar); }, { passive: true });
  ukur(); gambar();
}

export function hidupkanTintaNaik(): void {
  document.querySelectorAll<HTMLCanvasElement>('canvas.tinta-naik').forEach(siapkan);
}
