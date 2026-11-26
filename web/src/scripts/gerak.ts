// "Gambar hidup": ilustrasi HD diam digerakkan di shader WebGL, berulang tanpa batas.
// Efek per kotak (koordinat 0..1 dari kiri atas):
//   angin : kain/rambut/rumput bergoyang (opsional dikunci ke warna, mis. mantel ochre)
//   awan  : bagian terang bergeser pelan dan "mendidih"
//   hujan : goresan hujan prosedural
//   ayun  : kotak berayun di sekitar poros (lampu gantung)
//   kelip : kecerahan berdenyut (layar HP / TV)
//   kedip : kotak mata dipipihkan sebentar tiap `laju` detik
// Tanpa WebGL atau saat prefers-reduced-motion: gambar diam (latar CSS) tetap tampil.

export interface Efek {
  tipe: 'angin' | 'awan' | 'hujan' | 'ayun' | 'kelip' | 'kedip';
  kotak: [number, number, number, number];
  kuat?: number;
  laju?: number;
  /** angin: kunci warna [hue 0..1, toleransi, saturasi minimum] */
  warna?: [number, number, number];
  /** ayun: titik poros [x, y] */
  poros?: [number, number];
}
export interface Gerak { gambar: string; hp?: string; efek: Efek[] }

const MAX = 8;
const VS = 'attribute vec2 p;varying vec2 uv;void main(){uv=vec2(p.x*.5+.5,.5-p.y*.5);gl_Position=vec4(p,0.,1.);}';
const FS = `precision highp float;
varying vec2 uv;
uniform sampler2D img;
uniform float t;
uniform vec2 res;
uniform int n;
uniform vec4 rect[${MAX}];
uniform vec4 prm[${MAX}];
uniform vec4 key[${MAX}];
float hash(vec2 p){return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453);}
float noise(vec2 p){vec2 i=floor(p),f=fract(p);vec2 u=f*f*(3.-2.*f);
  return mix(mix(hash(i),hash(i+vec2(1,0)),u.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),u.x),u.y);}
float fbm(vec2 p){float v=0.,a=.5;for(int i=0;i<4;i++){v+=a*noise(p);p*=2.03;a*=.5;}return v;}
vec3 hsv(vec3 c){vec4 K=vec4(0.,-1./3.,2./3.,-1.);vec4 p=mix(vec4(c.bg,K.wz),vec4(c.gb,K.xy),step(c.b,c.g));
  vec4 q=mix(vec4(p.xyw,c.r),vec4(c.r,p.yzx),step(p.x,c.r));float d=q.x-min(q.w,q.y);
  return vec3(abs(q.z+(q.w-q.y)/(6.*d+1e-10)),d/(q.x+1e-10),q.x);}
float inRect(vec2 u,vec4 r,float s){vec2 a=smoothstep(r.xy,r.xy+s,u)*(1.-smoothstep(r.zw-s,r.zw,u));return a.x*a.y;}
float key1(vec2 u,vec4 k){vec3 c=hsv(texture2D(img,u).rgb);float dh=abs(c.x-k.x);dh=min(dh,1.-dh);
  return (1.-smoothstep(k.y*.6,k.y,dh))*smoothstep(k.z,k.z+.1,c.y);}
float colorKey(vec2 u,vec4 k){if(k.w<.5)return 1.;vec2 d=6./res;float s=0.;
  for(int y=-1;y<=1;y++)for(int x=-1;x<=1;x++)s+=key1(u+vec2(float(x),float(y))*d,k);return s/9.;}
void main(){
  vec2 u=uv;vec2 off=vec2(0.);float bright=0.;float rain=0.;
  for(int i=0;i<${MAX};i++){
    if(i>=n)break;
    vec4 r=rect[i];vec4 p=prm[i];vec4 k=key[i];float ty=p.x,kuat=p.y,laju=p.z;
    if(ty<1.5){
      float m=inRect(u,r,.03);if(m>0.)m*=colorKey(u,k);float h=clamp((u.y-r.y)/(r.w-r.y),0.,1.);
      float w=fbm(vec2(u.y*6.-t*laju*1.3,t*laju*.4))-.5;
      off+=m*vec2(w*kuat*(.3+h),(noise(vec2(u.x*9.,t*laju))-.5)*kuat*.25*h);
    }else if(ty<2.5){
      float m=inRect(u,r,.08);float L=dot(texture2D(img,u).rgb,vec3(.333));m*=smoothstep(.35,.6,L)*.9+.1;
      off+=m*vec2(sin(t*laju*.15)*kuat*1.5+(fbm(u*5.+vec2(t*laju*.08,0.))-.5)*kuat,(fbm(u*4.-vec2(0.,t*laju*.06))-.5)*kuat*.5);
    }else if(ty<3.5){
      vec2 q=vec2(u.x*res.x/res.y*60.+u.y*8.,u.y*6.+t*laju);vec2 cell=floor(q);float rnd=hash(cell);
      float st=step(.93,rnd)*smoothstep(0.,.25,fract(q.y))*(1.-smoothstep(.25,.9,fract(q.y)));
      st*=1.-smoothstep(0.,.1,abs(fract(q.x)-.5));rain=max(rain,st*kuat*inRect(u,r,0.));
    }else if(ty<4.5){
      float m=inRect(u,r,.02);float a=sin(t*laju)*kuat*m;vec2 pv=k.xy;vec2 d=u-pv;float ar=res.x/res.y;d.x*=ar;
      vec2 ro=vec2(d.x*cos(a)-d.y*sin(a),d.x*sin(a)+d.y*cos(a));ro.x/=ar;off+=(pv+ro)-u;
    }else if(ty<5.5){
      bright+=inRect(u,r,.04)*kuat*(.5+.5*sin(t*laju)+(noise(vec2(t*laju*3.,0.))-.5));
    }else{
      float ph=mod(t,laju);float c=smoothstep(0.,.07,ph)*(1.-smoothstep(.11,.18,ph));
      float m=inRect(u,r,0.);float cy=(r.y+r.w)*.5;off.y+=m*(cy-u.y)*c*-1.6;
    }
  }
  vec4 tx=texture2D(img,clamp(u+off,0.,1.));vec3 col=tx.rgb+bright;
  gl_FragColor=vec4(mix(col,vec3(.95,.93,.86),rain),tx.a);
}`;
const TIPE: Record<Efek['tipe'], number> = { angin: 1, awan: 2, hujan: 3, ayun: 4, kelip: 5, kedip: 6 };

function hidupkan(canvas: HTMLCanvasElement, reduce: boolean): void {
  const cfg = JSON.parse(canvas.dataset['gerak'] ?? '{}') as Gerak;
  const diam = (): void => canvas.classList.add('diam');
  if (reduce || !cfg.gambar) { diam(); return; }
  const gl = canvas.getContext('webgl', { antialias: false, premultipliedAlpha: false });
  if (!gl) { diam(); return; }
  const sh = (type: number, src: string): WebGLShader => {
    const s = gl.createShader(type) as WebGLShader;
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s) ?? 'shader');
    return s;
  };
  const pr = gl.createProgram() as WebGLProgram;
  gl.attachShader(pr, sh(gl.VERTEX_SHADER, VS));
  gl.attachShader(pr, sh(gl.FRAGMENT_SHADER, FS));
  gl.linkProgram(pr);
  gl.useProgram(pr);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
  const loc = gl.getAttribLocation(pr, 'p');
  gl.enableVertexAttribArray(loc);
  gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
  const U = (k: string): WebGLUniformLocation | null => gl.getUniformLocation(pr, k);
  const efek = cfg.efek.slice(0, MAX);
  const R = new Float32Array(MAX * 4), P = new Float32Array(MAX * 4), K = new Float32Array(MAX * 4);
  efek.forEach((e, i) => {
    R.set(e.kotak, i * 4);
    P.set([TIPE[e.tipe], e.kuat ?? 0.01, e.laju ?? 1, 0], i * 4);
    K.set(e.poros ? [e.poros[0], e.poros[1], 0, 0] : e.warna ? [e.warna[0], e.warna[1], e.warna[2], 1] : [0, 0, 0, 0], i * 4);
  });
  gl.uniform1i(U('n'), efek.length);
  gl.uniform4fv(U('rect'), R);
  gl.uniform4fv(U('prm'), P);
  gl.uniform4fv(U('key'), K);

  const img = new Image();
  img.decoding = 'async';
  let siap = false, jalan = false, raf = 0, akhir = 0;
  const t0 = performance.now();
  const gambar = (): void => { gl.uniform1f(U('t'), (performance.now() - t0) / 1000); gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4); };
  // 30 fps cukup untuk kain/kabut/hujan dan separuh beban GPU HP.
  const loop = (now: number): void => {
    if (!jalan || !siap) return;
    if (now - akhir >= 32) { akhir = now; gambar(); }
    raf = requestAnimationFrame(loop);
  };
  img.onerror = diam;
  img.onload = () => {
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
    canvas.width = img.naturalWidth;
    canvas.height = img.naturalHeight;
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.uniform2f(U('res'), canvas.width, canvas.height);
    siap = true;
    gambar();
    canvas.classList.add('hidup');
    if (jalan) raf = requestAnimationFrame(loop);
  };
  // Gambar diunduh saat adegan mendekati layar; hanya digambar saat terlihat (hemat kuota dan baterai HP).
  new IntersectionObserver(([e]) => {
    if (e?.isIntersecting && !img.src) img.src = cfg.gambar; // HP memakai bingkai tinggi yang memperbesar ilustrasi: selalu resolusi penuh
  }, { rootMargin: '150% 0px' }).observe(canvas);
  new IntersectionObserver(([e]) => {
    jalan = !!e?.isIntersecting;
    cancelAnimationFrame(raf);
    if (jalan && siap) raf = requestAnimationFrame(loop);
  }).observe(canvas);
}

export function hidupkanSemua(): void {
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
  document.querySelectorAll<HTMLCanvasElement>('canvas[data-gerak]').forEach((c) => {
    try { hidupkan(c, reduce); } catch (e) { console.warn('gerak', e); }
  });
}
