// Awan bergolak pembuka di GPU (WebGL2): metaball. Tiap piksel menjumlah medan r²/d² semua lingkaran awan
// (berdenyut + cipratan yang naik mengecil, dihitung di JS per frame) ditambah dua kotak dasar (pita + gunung);
// di atas ambang = awan. Hasilnya sama dengan versi SVG goo (blur + ambang) tapi tanpa menggambar ulang SVG
// besar tiap frame, jadi gulir tetap 60 fps. Hanya jalan saat terlihat. Tanpa WebGL2 / reduced-motion:
// SVG cadangan yang diam tetap dipakai.
import type { AwanData } from '../data/tinta';
import { sedangGulir } from './gulir-aktif';

const MAKS = 240;
const VS = `#version 300 es
in vec2 p; void main(){ gl_Position = vec4(p, 0.0, 1.0); }`;
const FS = `#version 300 es
precision highp float;
uniform vec3 uC[${MAKS}];
uniform int uN;
uniform vec4 uMap;      // skala, geser x, geser y (piksel kanvas -> viewBox), tinggi kanvas
uniform vec4 uKotak;    // yPita, gunung x0, x1, y
uniform vec3 uWarna;
uniform float uAtas;   // y viewBox teratas yang mungkin terisi (lewati piksel di atasnya)
out vec4 o;
void main(){
  vec2 px = vec2(gl_FragCoord.x, uMap.w - gl_FragCoord.y);
  vec2 v = (px - uMap.yz) / uMap.x;
  // kernel berjangkauan terbatas (R = 1,2 r: tonjolan lebih tegas, bergumpal seperti referensi): lingkaran sendirian tepat berjari-jari r pada ambang 1,
  // lingkaran yang berdekatan menyatu seperti filter goo (blur + ambang), tanpa ekor jauh
  const float K = 1.0 / 0.09336; // 1 / (1 - 1/1.2^2)^2
  float f = 0.0;
  float dp = uKotak.x - v.y;
  f += dp <= 0.0 ? 4.0 : K * pow(max(0.0, 1.0 - dp * dp / 282.24), 2.0);   // R = 1,2 x 14
  if (v.x > uKotak.y && v.x < uKotak.z) { float dg = uKotak.w - v.y; f += dg <= 0.0 ? 4.0 : K * pow(max(0.0, 1.0 - dg * dg / 282.24), 2.0); }
  // di atas awan tertinggi: kosong; jauh di bawah garis pita: pasti padat. Hanya pita di antaranya yang
  // menjumlah lingkaran (tanpa return dini supaya fwidth di bawah tetap terdefinisi)
  bool hitung = v.y >= uAtas && f < 4.0;
  for (int i = 0; i < ${MAKS}; i++) {
    if (!hitung || i >= uN) break;
    vec3 c = uC[i];
    vec2 d = v - c.xy;
    float R2 = c.z * c.z * 1.44;
    float q = dot(d, d);
    if (q < R2) { float k = 1.0 - q / R2; f += K * k * k; }
  }
  // medan dipotong di 2 sebelum fwidth: lonjakan jauh di dalam awan (kotak, batas cull) tidak boleh
  // melebarkan tepi lunak jadi garis samar
  float fc = min(f, 2.0);
  float w = fwidth(fc) * 0.8;
  float a = smoothstep(1.0 - w, 1.0 + w, fc);
  // bayangan lunak di tepi tiap gumpalan dan celah antar gumpalan (medan dekat ambang = tepi): awan terasa
  // bervolume seperti kembang kol, bagian dalam tetap krem rata menyatu dengan kertas
  vec3 warna = mix(uWarna * vec3(0.885, 0.875, 0.86), uWarna, smoothstep(1.0, 1.7, fc));
  o = vec4(warna * a, a);
}`;

// ---- jalur cepat (dua tahap) ----
// Versi satu tahap di atas menghitung SETIAP piksel terhadap SEMUA lingkaran (~240): di GPU HP itu ratusan juta
// iterasi per frame (pembuka 130-550 ms/frame di GPU lemah). Jalur cepat: (1) tiap lingkaran digambar sebagai kotak
// kecil seluas jangkauannya (instancing) dan sumbangan medannya DIJUMLAHKAN ke tekstur medan R16F (blend ONE,ONE);
// (2) satu lintasan layar penuh menambah dua kotak dasar lalu memakai ambang + bayangan yang sama persis.
// Beban jadi sebanding luas awan, bukan piksel x jumlah lingkaran. Butuh EXT_color_buffer_float; tanpa itu jalur lama.
const VS_L = `#version 300 es
in vec2 p;          // sudut kotak -1..1
in vec3 c;          // per lingkaran: x, y, r (satuan viewBox)
uniform vec4 uMap;  // skala, geser x, geser y, tinggi kanvas
uniform vec2 uUk;   // ukuran kanvas (piksel)
out vec2 d; flat out float R2;
void main(){
  float R = c.z * 1.2;
  d = p * R; R2 = R * R;
  vec2 px = uMap.yz + (c.xy + d) * uMap.x;            // piksel kanvas, y ke bawah
  gl_Position = vec4(px.x / uUk.x * 2.0 - 1.0, 1.0 - px.y / uUk.y * 2.0, 0.0, 1.0);
}`;
const FS_L = `#version 300 es
precision highp float;
in vec2 d; flat in float R2;
out vec4 o;
void main(){
  float q = dot(d, d);
  if (q >= R2) discard;
  float k = 1.0 - q / R2;
  o = vec4((1.0 / 0.09336) * k * k, 0.0, 0.0, 0.0);
}`;
const FS_A = `#version 300 es
precision highp float;
uniform sampler2D uMedan;
uniform vec4 uMap;
uniform vec4 uKotak;
uniform vec3 uWarna;
out vec4 o;
void main(){
  vec2 px = vec2(gl_FragCoord.x, uMap.w - gl_FragCoord.y);
  vec2 v = (px - uMap.yz) / uMap.x;
  const float K = 1.0 / 0.09336;
  float f = texelFetch(uMedan, ivec2(gl_FragCoord.xy), 0).r;
  float dp = uKotak.x - v.y;
  f += dp <= 0.0 ? 4.0 : K * pow(max(0.0, 1.0 - dp * dp / 282.24), 2.0);
  if (v.x > uKotak.y && v.x < uKotak.z) { float dg = uKotak.w - v.y; f += dg <= 0.0 ? 4.0 : K * pow(max(0.0, 1.0 - dg * dg / 282.24), 2.0); }
  float fc = min(f, 2.0);
  float w = fwidth(fc) * 0.8;
  float a = smoothstep(1.0 - w, 1.0 + w, fc);
  vec3 warna = mix(uWarna * vec3(0.885, 0.875, 0.86), uWarna, smoothstep(1.0, 1.7, fc));
  o = vec4(warna * a, a);
}`;

const geser = { pita: 0, gunung: 0 };
/** Dipanggil komik-tinta.ts saat gulir: geser turun pita dan gunung (satuan viewBox). */
export function geserAwan(pita: number, gunung: number): void {
  if (geser.pita === pita && geser.gunung === gunung) return;
  geser.pita = pita; geser.gunung = gunung; berubah = true; minta?.();
}
let berubah = true;
let minta: (() => void) | null = null;

export function hidupkanAwanGL(): boolean {
  const kv = document.querySelector<HTMLCanvasElement>('canvas.awan-gl');
  if (!kv || matchMedia('(prefers-reduced-motion: reduce)').matches) return false;
  const gl = kv.getContext('webgl2', { premultipliedAlpha: true, antialias: false, alpha: true });
  if (!gl) return false;
  const data = JSON.parse(kv.dataset['awan']!) as AwanData;
  const n = Math.min(MAKS, data.c.length / 9);
  const sh = (t: number, src: string): WebGLShader => { const s = gl.createShader(t)!; gl.shaderSource(s, src); gl.compileShader(s); return s; };
  const program = (vs: string, fs: string): WebGLProgram | null => {
    const pr = gl.createProgram()!;
    gl.attachShader(pr, sh(gl.VERTEX_SHADER, vs)); gl.attachShader(pr, sh(gl.FRAGMENT_SHADER, fs)); gl.linkProgram(pr);
    return gl.getProgramParameter(pr, gl.LINK_STATUS) ? pr : null;
  };
  const arr = new Float32Array(MAKS * 3);
  const warna: [number, number, number] = [0xef / 255, 0xed / 255, 0xe6 / 255];
  let jalurLamaHp = false;
  let W = 1, H = 1, map: [number, number, number, number] = [1, 0, 0, 1];
  // posisi lingkaran pada waktu t (sama untuk kedua jalur); hasil di arr, kembalikan y teratas
  const hitungLingkaran = (t: number): number => {
    const c = data.c;
    let atas = 1e9;
    for (let i = 0; i < n; i++) {
      const j = i * 9, g = c[j]!, jenis = c[j + 1]!;
      let x = c[j + 2]!, y = c[j + 3]! + (g ? geser.gunung : geser.pita), r = c[j + 4]!;
      const dur = c[j + 5]!, jeda = c[j + 6]!;
      if (jenis === 0) {
        // denyut bolak-balik ease-in-out: skala 0,86 -> 1,14 sambil naik 4
        let u = ((t - jeda) / dur) % 2; if (u < 0) u += 2; if (u > 1) u = 2 - u;
        const e = 0.5 - 0.5 * Math.cos(Math.PI * u);
        r *= 0.86 + 0.28 * e; y -= 4 * e;
      } else {
        // cipratan: lepas lalu naik (ease-in) sambil mengecil sampai hilang
        let u = ((t - jeda) / dur) % 1; if (u < 0) u += 1;
        const e = u * u;
        x += c[j + 7]! * e; y += c[j + 8]! * e; r *= 1 - 0.85 * e;
        if (u > 0.85) r *= (1 - u) / 0.15;
      }
      arr[i * 3] = x; arr[i * 3 + 1] = y; arr[i * 3 + 2] = Math.max(0, r);
      if (y - r * 1.2 < atas) atas = y - r * 1.2;
    }
    return atas;
  };
  const ukurKanvas = (): boolean => {
    const r = kv.getBoundingClientRect();
    // resolusi dibatasi: tepi awan memang lunak, piksel lebih sedikit = jauh lebih ringan
    // jalur lama di HP (GPU tanpa tekstur float): resolusi diturunkan, tiap piksel menghitung semua lingkaran
    const q = Math.min(devicePixelRatio || 1, r.width > 1000 ? 0.6 : jalurLamaHp ? 0.7 : 1.25);
    const w = Math.max(1, Math.round(r.width * q)), h = Math.max(1, Math.round(r.height * q));
    const beda = w !== W || h !== H;
    W = w; H = h;
    if (kv.width !== W || kv.height !== H) { kv.width = W; kv.height = H; }
    // kanvas 1,6x tinggi wadah (ruang untuk puncak + cipratan), wadah = viewBox 1600x700 xMidYMax slice
    const sk = Math.max(W / 1600, H / 1.6 / 700);
    map = [sk, (W - 1600 * sk) / 2, H - 700 * sk, H];
    return beda;
  };

  let ukur: () => void, gambar: (t: number) => void;
  const cepat = !!gl.getExtension('EXT_color_buffer_float') && new URLSearchParams(location.search).get('awan') !== 'lama';
  const prL = cepat ? program(VS_L, FS_L) : null, prA = cepat ? program(VS, FS_A) : null;
  jalurLamaHp = !(prL && prA) && matchMedia('(pointer: coarse)').matches && new URLSearchParams(location.search).get('awan') !== 'lama';
  if (prL && prA) {
    // ---- jalur cepat ----
    const quad = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, quad);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const inst = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, inst);
    gl.bufferData(gl.ARRAY_BUFFER, arr.byteLength, gl.DYNAMIC_DRAW);
    const vaoL = gl.createVertexArray()!; gl.bindVertexArray(vaoL);
    const aP = gl.getAttribLocation(prL, 'p'), aC = gl.getAttribLocation(prL, 'c');
    gl.bindBuffer(gl.ARRAY_BUFFER, quad); gl.enableVertexAttribArray(aP); gl.vertexAttribPointer(aP, 2, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ARRAY_BUFFER, inst); gl.enableVertexAttribArray(aC); gl.vertexAttribPointer(aC, 3, gl.FLOAT, false, 0, 0);
    gl.vertexAttribDivisor(aC, 1);
    const tri = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, tri);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const vaoA = gl.createVertexArray()!; gl.bindVertexArray(vaoA);
    const aA = gl.getAttribLocation(prA, 'p'); gl.enableVertexAttribArray(aA); gl.vertexAttribPointer(aA, 2, gl.FLOAT, false, 0, 0);
    gl.bindVertexArray(null);
    const tex = gl.createTexture()!, fb = gl.createFramebuffer()!;
    const uL = { map: gl.getUniformLocation(prL, 'uMap'), uk: gl.getUniformLocation(prL, 'uUk') };
    const uA = { map: gl.getUniformLocation(prA, 'uMap'), kotak: gl.getUniformLocation(prA, 'uKotak'), warna: gl.getUniformLocation(prA, 'uWarna'), medan: gl.getUniformLocation(prA, 'uMedan') };
    gl.useProgram(prA); gl.uniform3f(uA.warna, ...warna); gl.uniform1i(uA.medan, 0);
    ukur = (): void => {
      ukurKanvas();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.R16F, W, H, 0, gl.RED, gl.HALF_FLOAT, null);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    };
    gambar = (t: number): void => {
      hitungLingkaran(t);
      // tahap 1: medan lingkaran ke tekstur
      gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
      gl.viewport(0, 0, W, H);
      gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
      gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE);
      gl.useProgram(prL);
      gl.uniform4f(uL.map, ...map); gl.uniform2f(uL.uk, W, H);
      gl.bindBuffer(gl.ARRAY_BUFFER, inst); gl.bufferSubData(gl.ARRAY_BUFFER, 0, arr, 0, n * 3);
      gl.bindVertexArray(vaoL);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, n);
      gl.disable(gl.BLEND);
      // tahap 2: ambang + bayangan ke layar
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.viewport(0, 0, W, H);
      gl.useProgram(prA);
      gl.uniform4f(uA.map, ...map);
      gl.uniform4f(uA.kotak, data.yPita + geser.pita, data.gunung[0], data.gunung[1], data.gunung[2] + geser.gunung);
      gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.bindVertexArray(vaoA);
      gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.bindVertexArray(null);
    };
  } else {
    // ---- jalur lama (satu tahap) ----
    const pr = program(VS, FS);
    if (!pr) return false;
    gl.useProgram(pr);
    const buf = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const lp = gl.getAttribLocation(pr, 'p'); gl.enableVertexAttribArray(lp); gl.vertexAttribPointer(lp, 2, gl.FLOAT, false, 0, 0);
    const uC = gl.getUniformLocation(pr, 'uC'), uN = gl.getUniformLocation(pr, 'uN'), uMap = gl.getUniformLocation(pr, 'uMap');
    const uKotak = gl.getUniformLocation(pr, 'uKotak'), uWarna = gl.getUniformLocation(pr, 'uWarna'), uAtas = gl.getUniformLocation(pr, 'uAtas');
    gl.uniform1i(uN, n);
    gl.uniform3f(uWarna, ...warna);
    ukur = (): void => { ukurKanvas(); gl.viewport(0, 0, W, H); gl.uniform4f(uMap, ...map); };
    gambar = (t: number): void => {
      const atas = hitungLingkaran(t);
      gl.uniform1f(uAtas, atas - 4);
      gl.uniform3fv(uC, arr);
      gl.uniform4f(uKotak, data.yPita + geser.pita, data.gunung[0], data.gunung[1], data.gunung[2] + geser.gunung);
      gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    };
  }
  (window as unknown as { __awanJalur?: string }).__awanJalur = prL && prA ? 'cepat' : 'lama';
  ukur();
  new ResizeObserver(() => { ukur(); gambar(performance.now() / 1000); }).observe(kv);
  // awan bergolak cukup 30 fps; saat posisinya digeser gulir, digambar tiap frame supaya ikut gulir mulus
  let tampak = false, jalan = false, lalu = 0;
  const frame = (ms: number): void => {
    if (!tampak || document.hidden) { jalan = false; return; }
    // saat jari menggulir (HP) hanya digambar kalau posisinya digeser gulir, golakan waktu menunggu
    if (berubah || (!sedangGulir() && ms - lalu > 32)) { berubah = false; lalu = ms; gambar(ms / 1000); }
    requestAnimationFrame(frame);
  };
  minta = (): void => { if (!jalan && tampak && !document.hidden) { jalan = true; requestAnimationFrame(frame); } };
  new IntersectionObserver((es) => { tampak = es[0]!.isIntersecting; minta?.(); }).observe(kv);
  document.addEventListener('visibilitychange', () => minta?.());
  document.documentElement.classList.add('awan-gl-aktif');
  gambar(0);
  return true;
}
