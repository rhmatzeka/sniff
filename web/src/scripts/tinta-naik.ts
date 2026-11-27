// Peralihan Bab 4 -> Bab 5 (meniru santionispirits): dari kertas, tinta garis vertikal bergelombang naik makin
// rapat sampai layar hitam pekat. Medan = gradien atas->bawah + gumpalan noise memanjang, dirender sebagai
// layar garis (line-screen) seperti cetakan cukilan. Digambar SEKALI per ukuran kanvas (WebGL2, tanpa animasi
// waktu); kanvas bergulir bersama halaman jadi tidak ada biaya per frame dan tidak pernah tertinggal gulir.
// Tanpa WebGL2: gradien CSS di wadah (.vn-tinta) tetap tampil.
const VS = `#version 300 es
in vec2 p; void main(){ gl_Position = vec4(p, 0.0, 1.0); }`;
const FS = `#version 300 es
precision highp float;
uniform vec2 uUkuran;   // piksel kanvas
uniform float uSkala;   // piksel kanvas per px CSS
uniform float uHp;      // 1 = layar sempit (garis sedikit lebih rapat, gumpalan lebih kecil)
out vec4 o;
float hash(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p){
  vec2 i = floor(p), f = fract(p), u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
float fbm(vec2 p){ float s = 0.0, a = 0.5; for (int i = 0; i < 5; i++){ s += a * noise(p); p = p * 2.03 + 17.1; a *= 0.5; } return s; }
void main(){
  vec2 px = vec2(gl_FragCoord.x, uUkuran.y - gl_FragCoord.y) / uSkala;   // px CSS dari kiri atas
  float H = uUkuran.y / uSkala;
  float y = px.y / H;                                                      // 0 kertas .. 1 hitam
  float sk = mix(1.0, 0.55, uHp);
  // gumpalan asap tinta memanjang vertikal (puncak membulat) + rincian
  float n = fbm(vec2(px.x / (210.0 * sk), px.y / (300.0 * sk)));
  float n2 = fbm(vec2(px.x / (60.0 * sk), px.y / (170.0 * sk)) + 7.3);
  // medan kontras tinggi: sebagian besar kertas bersih atau hitam pekat, garis hanya di pita peralihan
  float f = (y - 0.52) * 3.2 + (n - 0.5) * 2.6 + (n2 - 0.5) * 0.8;
  float gelap = smoothstep(-0.75, 0.75, f);
  // garis vertikal tebal bergelombang
  float P = mix(11.0, 6.0, uHp);
  float xx = px.x + P * 0.28 * sin(px.y / 26.0 + px.x / 211.0) + (n2 - 0.5) * P * 2.4;
  float garis = 0.5 + 0.5 * cos(6.2831853 * xx / P);
  // garis diputus-putus per lajur (coretan pendek di bagian tipis, seperti referensi)
  float putus = noise(vec2(floor(xx / P) * 3.1, px.y / 30.0));
  gelap += (putus - 0.5) * 0.9 * gelap * (1.0 - gelap);
  // coretan lepas jarang di atas gumpalan
  gelap = max(gelap, step(0.93, noise(vec2(floor(xx / P) * 7.7, px.y / 22.0))) * smoothstep(0.08, 0.45, y) * 0.55);
  // tepi atas bersih (menyambung kertas Bab 4); dasar pekat bergumpal (menyambung atap aula yang hitam)
  gelap *= smoothstep(0.03, 0.2, y);
  // garis setipis rambut (di bawah ~1,5 px) jadi abu-abu samar: dibuang, garis mulai dari tebal minimum
  gelap *= step(0.1, gelap);
  gelap = max(gelap, smoothstep(0.8, 0.9, y + (n - 0.5) * 0.22) * 2.0);
  gelap = max(gelap, step(0.985, y) * 2.0);
  float d = gelap - garis - 0.05;   // gelap 0 = kertas bersih (tanpa garis rambut)
  float w = max(fwidth(d) * 0.7, 1e-3);
  float a = smoothstep(-w, w, d);
  vec3 kertas = vec3(239.0, 237.0, 230.0) / 255.0, tinta = vec3(20.0, 17.0, 16.0) / 255.0;
  o = vec4(mix(kertas, tinta, a), 1.0);
}`;

function siapkan(kv: HTMLCanvasElement): void {
  const gl = kv.getContext('webgl2', { antialias: false, alpha: false, depth: false, stencil: false });
  if (!gl) return;
  const sh = (t: number, s: string): WebGLShader => { const x = gl.createShader(t)!; gl.shaderSource(x, s); gl.compileShader(x); return x; };
  const pr = gl.createProgram()!;
  gl.attachShader(pr, sh(gl.VERTEX_SHADER, VS)); gl.attachShader(pr, sh(gl.FRAGMENT_SHADER, FS));
  gl.linkProgram(pr);
  if (!gl.getProgramParameter(pr, gl.LINK_STATUS)) return;
  gl.useProgram(pr);
  const buf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const loc = gl.getAttribLocation(pr, 'p');
  gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
  const uU = gl.getUniformLocation(pr, 'uUkuran'), uS = gl.getUniformLocation(pr, 'uSkala'), uH = gl.getUniformLocation(pr, 'uHp');
  let ukuran = '';
  const gambar = (): void => {
    const w = kv.clientWidth, h = kv.clientHeight;
    if (!w || !h) return;
    // kerapatan piksel dibatasi (maks 2x dan ~5 juta piksel) supaya tekstur kanvas tidak boros memori
    const s = Math.min(devicePixelRatio || 1, 2, Math.sqrt(5e6 / (w * h)));
    const kunci = `${w}x${h}@${s.toFixed(3)}`;
    if (kunci === ukuran) return;
    ukuran = kunci;
    kv.width = Math.round(w * s); kv.height = Math.round(h * s);
    gl.viewport(0, 0, kv.width, kv.height);
    gl.uniform2f(uU, kv.width, kv.height); gl.uniform1f(uS, kv.width / w); gl.uniform1f(uH, w < 700 ? 1 : 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    kv.classList.add('siap');
  };
  new ResizeObserver(gambar).observe(kv);
  kv.addEventListener('webglcontextrestored', () => { ukuran = ''; siapkan(kv); });
  gambar();
}

export function hidupkanTintaNaik(): void {
  document.querySelectorAll<HTMLCanvasElement>('canvas.tinta-naik').forEach(siapkan);
}
