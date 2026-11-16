// Semua aset dibuat di kode: geometri primitif, tekstur kanvas, shader. Tanpa file eksternal.
import {
  AdditiveBlending,
  BoxGeometry,
  BufferAttribute,
  BufferGeometry,
  CanvasTexture,
  ConeGeometry,
  CylinderGeometry,
  DoubleSide,
  Group,
  InstancedBufferAttribute,
  InstancedMesh,
  Points,
  PointsMaterial,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  PlaneGeometry,
  RingGeometry,
  Scene,
  ShaderMaterial,
  SphereGeometry,
  Vector3,
  type Object3D,
} from 'three';
import { COMMON, PAL, Parts, buildingMaterial, hullMaterial, toonMaterial, type Uniforms } from './toon';

const FONT = 'Bangers, Impact, "Arial Narrow Bold", sans-serif';

function canvas(w: number, h: number): [HTMLCanvasElement, CanvasRenderingContext2D] {
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  return [c, c.getContext('2d')!];
}
const tex = (c: HTMLCanvasElement): CanvasTexture => {
  const t = new CanvasTexture(c);
  t.generateMipmaps = false;
  t.minFilter = 1006; // LinearFilter
  return t;
};

function text(ctx: CanvasRenderingContext2D, s: string, x: number, y: number, size: number, fill: string, stroke = '', lw = 0): void {
  ctx.font = `${size}px ${FONT}`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.lineJoin = 'round';
  if (stroke) {
    ctx.lineWidth = lw;
    ctx.strokeStyle = stroke;
    ctx.strokeText(s, x, y);
  }
  ctx.fillStyle = fill;
  ctx.fillText(s, x, y);
}

function roundBox(w: number, h: number, d: number, r: number, seg = 6): BoxGeometry {
  const g = new BoxGeometry(w, h, d, seg, seg, seg);
  const p = g.getAttribute('position');
  const n = g.getAttribute('normal');
  const v = new Vector3();
  const c = new Vector3();
  const cl = (x: number, a: number): number => Math.max(-a, Math.min(a, x));
  for (let i = 0; i < p.count; i++) {
    v.fromBufferAttribute(p, i);
    c.set(cl(v.x, w / 2 - r), cl(v.y, h / 2 - r), cl(v.z, d / 2 - r));
    v.sub(c);
    const l = v.length();
    if (l > 1e-6) {
      v.divideScalar(l);
      p.setXYZ(i, c.x + v.x * r, c.y + v.y * r, c.z + v.z * r);
      n.setXYZ(i, v.x, v.y, v.z);
    }
  }
  return g;
}

/** Mesh berwarna dengan garis tinta; mengembalikan grup (badan + cangkang). */
function inked(geo: BufferGeometry, u: Uniforms, thick = 1): Group {
  const g = new Group();
  g.add(new Mesh(geo, toonMaterial(u)), new Mesh(geo, hullMaterial(u, thick)));
  return g;
}

// ---------------------------------------------------------------- langit, tanah, kota

function sky(): Mesh {
  const m = new ShaderMaterial({
    side: 1,
    depthWrite: false,
    vertexShader: `varying vec3 vD; void main(){ vD=normalize(position); vec4 p=projectionMatrix*viewMatrix*(modelMatrix*vec4(position,1.)); gl_Position=p.xyww; }`,
    fragmentShader: `varying vec3 vD; uniform float uDanger;
      void main(){
        float h=vD.y;
        vec3 top=vec3(.04,.028,.036), hor=vec3(.30,.10,.11)+vec3(.12,0.,0.)*uDanger;
        vec3 col=mix(hor,top,smoothstep(-.02,.5,h));
        col=mix(col,vec3(.05,.03,.035),smoothstep(0.,-.25,h));
        vec3 md=normalize(vec3(-.2,.26,-.95)); float d=dot(vD,md);
        col+=smoothstep(.93,1.,d)*vec3(.34,.22,.22)*.6;
        col=mix(col,vec3(.95,.9,.8),smoothstep(.9962,.9968,d));
        float c=sin(vD.x*9.+vD.y*30.)*sin(vD.x*5.-vD.y*14.+1.);
        col*=1.-.3*smoothstep(.1,.8,c)*smoothstep(.04,.2,h)*(1.-smoothstep(.4,.55,h));
        gl_FragColor=vec4(col,1.);
      }`,
    uniforms: { uDanger: { value: 0 } },
  });
  const s = new Mesh(new SphereGeometry(100, 24, 14), m);
  s.renderOrder = -10;
  return s;
}

function ground(u: Uniforms): Mesh {
  const m = new ShaderMaterial({
    uniforms: u,
    vertexShader: `varying vec3 vW; void main(){ vec4 w=modelMatrix*vec4(position,1.); vW=w.xyz; gl_Position=projectionMatrix*viewMatrix*w; }`,
    fragmentShader: `varying vec3 vW; ${COMMON}
      void main(){
        vec3 col=vec3(.045,.036,.042);
        float ax=abs(vW.x);
        float curb=step(5.1,ax)*step(ax,5.5);
        col=mix(col,vec3(.18,.14,.14),curb);
        col=mix(col,vec3(.075,.06,.065),step(5.5,ax));
        float dash=step(abs(vW.x),.1)*step(mod(vW.z,3.2),1.7);
        col=mix(col,vec3(.55,.5,.42),dash*.6);
        float puddle=smoothstep(.45,.75,sin(vW.x*.9+1.)*sin(vW.z*.7)+.15*sin(vW.z*2.3));
        float k=.35+puddle*.65;
        float dr=length(vec2(vW.x*1.5,(vW.z-uRedPos.z)*.45));
        col+=vec3(.7,.11,.1)*exp(-dr*dr/9.)*.4*uRedAmt*k;
        float dl=length(vW.xz-uLamp.xz);
        col+=vec3(.7,.62,.45)*exp(-dl*dl/7.)*.45*k;
        col+=vec3(.5,.09,.08)*exp(-pow(abs(vW.x+6.2)*.7,2.)-pow((vW.z+3.)*.15,2.))*.25*k;
        
        col=mix(col,col*vec3(1.2,.8,.8),uDanger*.3);
        gl_FragColor=vec4(haze(col,vW),1.);
      }`,
  });
  const g = new Mesh(new PlaneGeometry(80, 100).rotateX(-Math.PI / 2), m);
  g.position.set(0, 0, -15);
  return g;
}

function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Gedung low-poly instanced: 56 instance (badan + susunan atas), satu draw + satu garis tinta. */
function city(u: Uniforms): Group {
  const r = rng(11);
  const mats: Matrix4[] = [];
  const seeds: number[] = [];
  const add = (x: number, y: number, z: number, w: number, h: number, d: number): void => {
    mats.push(new Matrix4().makeScale(w, h, d).setPosition(x, y + h / 2, z));
    seeds.push(r(), r());
  };
  for (const side of [-1, 1]) {
    for (let i = 0; i < 10; i++) {
      const z = 14 - i * 6.6;
      const w = 4 + r() * 1.6;
      const h = 7 + r() * 10;
      const x = side * (7.4 + w / 2 + r() * 0.8);
      add(x, 0, z, w, h, 4.2);
      if (i % 2 === 0 && mats.length < 52) add(x, h, z, w * 0.62, 2 + r() * 3.5, 3);
    }
  }
  for (let i = 0; i < 4; i++) add(-13 + i * 8.7, 0, -48, 8.4, 8 + r() * 5, 6);
  const geo = new BoxGeometry(1, 1, 1);
  const n = Math.min(mats.length, 60);
  const mesh = new InstancedMesh(geo, buildingMaterial(u), n);
  const g2 = geo.clone();
  mesh.geometry.setAttribute('aSeed', new InstancedBufferAttribute(new Float32Array(seeds.slice(0, n * 2)), 2));
  mats.slice(0, n).forEach((m, i) => mesh.setMatrixAt(i, m));
  // garis tinta: kotak dengan normal sudut, instanced
  const hull = new InstancedMesh(g2, hullMaterial(u, 1.4), n);
  const hn = new Float32Array(24 * 3);
  const pa = g2.getAttribute('position');
  for (let i = 0; i < pa.count; i++) {
    const v = new Vector3().fromBufferAttribute(pa, i).normalize();
    hn.set([v.x, v.y, v.z], i * 3);
  }
  g2.setAttribute('hn', new BufferAttribute(hn, 3));
  mats.slice(0, n).forEach((m, i) => hull.setMatrixAt(i, m));
  const g = new Group();
  g.add(mesh, hull);
  return g;
}

const glowTex = ((): CanvasTexture => {
  const [c, x] = canvas(64, 64);
  const gr = x.createRadialGradient(32, 32, 0, 32, 32, 32);
  gr.addColorStop(0, 'rgba(255,255,255,1)');
  gr.addColorStop(0.4, 'rgba(255,255,255,.35)');
  gr.addColorStop(1, 'rgba(255,255,255,0)');
  x.fillStyle = gr;
  x.fillRect(0, 0, 64, 64);
  return tex(c);
})();

function glow(color: number, w: number, h: number, a = 0.6): Mesh {
  const m = new Mesh(
    new PlaneGeometry(w, h),
    new MeshBasicMaterial({ map: glowTex, color, transparent: true, opacity: a, blending: AdditiveBlending, depthWrite: false }),
  );
  return m;
}

function sign(label: string, w: number): Group {
  const [c, x] = canvas(512, 200);
  x.fillStyle = '#140d0e';
  x.fillRect(0, 0, 512, 200);
  x.strokeStyle = '#ff5a52';
  x.lineWidth = 8;
  x.shadowColor = '#ff2a24';
  x.shadowBlur = 26;
  x.strokeRect(14, 14, 484, 172);
  x.fillStyle = '#ff8a80';
  x.shadowBlur = 30;
  text(x, label, 256, 104, 112, '#ffb0a8');
  text(x, label, 256, 104, 112, '#ff7a70');
  const t = tex(c);
  const g = new Group();
  const m = new Mesh(new PlaneGeometry(w, (w * 200) / 512), new MeshBasicMaterial({ map: t }));
  const gl = glow(0xc82924, w * 2, w * 1.1, 0.7);
  gl.position.z = -0.1;
  g.add(gl, m);
  return g;
}

function lamp(u: Uniforms): Group {
  const p = new Parts();
  p.add(new CylinderGeometry(0.1, 0.14, 7, 8), 0x2a2222, [0, 3.5, 0]);
  p.add(new BoxGeometry(1.5, 0.1, 0.1), 0x2a2222, [0.7, 7, 0]);
  p.add(new CylinderGeometry(0.5, 0.2, 0.3, 10), 0x1d1717, [1.45, 7.05, 0]);
  const g = new Group();
  g.add(inked(p.build(), u, 1.2));
  const bulb = new Mesh(new SphereGeometry(0.2, 10, 8), new MeshBasicMaterial({ color: 0xfff1cf }));
  bulb.position.set(1.45, 6.85, 0);
  const cone = new Mesh(
    new ConeGeometry(2.9, 7, 24, 1, true).translate(0, -3.5, 0),
    new ShaderMaterial({
      transparent: true,
      depthWrite: false,
      blending: AdditiveBlending,
      side: DoubleSide,
      vertexShader: `varying float vY; void main(){ vY=position.y; gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.); }`,
      fragmentShader: `varying float vY; void main(){ float a=smoothstep(-7.,0.,vY); gl_FragColor=vec4(vec3(.95,.8,.55)*a*.14,1.); }`,
    }),
  );
  cone.position.set(1.45, 6.9, 0);
  g.add(bulb, cone);
  return g;
}

// ---------------------------------------------------------------- hujan

export interface Rain {
  mesh: Mesh;
  uniforms: { uTime: { value: number }; uBot: { value: Vector3 } };
  setCount(n: number): void;
}

function rain(max: number, u: Uniforms): Rain {
  const r = rng(5);
  const pos = new Float32Array(max * 4 * 3);
  const cor = new Float32Array(max * 4 * 2);
  const rnd = new Float32Array(max * 4);
  const idx = new Uint16Array(max * 6);
  for (let i = 0; i < max; i++) {
    const x = (r() - 0.5) * 26;
    const y = r() * 20;
    const z = -10 + r() * 26;
    const q = r();
    for (let k = 0; k < 4; k++) {
      pos.set([x, y, z], (i * 4 + k) * 3);
      cor.set([k % 2 ? 1 : -1, k < 2 ? 0 : 1], (i * 4 + k) * 2);
      rnd[i * 4 + k] = q;
    }
    idx.set([i * 4, i * 4 + 1, i * 4 + 2, i * 4 + 1, i * 4 + 3, i * 4 + 2], i * 6);
  }
  const g = new BufferGeometry();
  g.setAttribute('aBase', new BufferAttribute(pos, 3));
  g.setAttribute('aC', new BufferAttribute(cor, 2));
  g.setAttribute('aR', new BufferAttribute(rnd, 1));
  g.setAttribute('position', new BufferAttribute(new Float32Array(max * 4 * 3), 3));
  g.setIndex(new BufferAttribute(idx, 1));
  const uniforms = { uTime: u.uTime, uBot: { value: new Vector3(0, 2.4, 1) } };
  const m = new ShaderMaterial({
    transparent: true,
    depthWrite: false,
    uniforms: { ...uniforms, uRes: u.uRes, uH: { value: 20 }, uW: { value: 1.6 } },
    vertexShader: `attribute vec3 aBase; attribute vec2 aC; attribute float aR;
      uniform float uTime,uH,uW; uniform vec2 uRes; varying vec3 vW; varying float vA;
      void main(){
        float y=mod(aBase.y-uTime*(15.+aR*9.),uH);
        vec3 b=vec3(aBase.x+y*.1,y,aBase.z);
        vec3 t=b+vec3(.1,1.+aR*.6,0.);
        vec4 pa=projectionMatrix*viewMatrix*vec4(b,1.); vec4 pb=projectionMatrix*viewMatrix*vec4(t,1.);
        vec2 d=(pb.xy/pb.w-pa.xy/pa.w)*uRes; float dl=length(d); d=dl>1e-4?d/dl:vec2(0.,1.);
        vec2 pp=vec2(-d.y,d.x);
        vec4 p=mix(pa,pb,aC.y); p.xy+=pp*aC.x*uW/uRes*p.w;
        gl_Position=p; vW=b;
        vA=smoothstep(0.,1.5,y)*smoothstep(uH,uH-3.,y)*(.55+.45*aR);
      }`,
    fragmentShader: `uniform vec3 uBot; varying vec3 vW; varying float vA;
      void main(){
        float g=smoothstep(6.,.6,distance(vW,uBot));
        vec3 c=mix(vec3(.82,.78,.7),vec3(1.,.2,.17),g);
        gl_FragColor=vec4(c,vA*(.3+.6*g));
      }`,
  });
  const mesh = new Mesh(g, m);
  mesh.renderOrder = 5;
  return {
    mesh,
    uniforms,
    setCount(n) {
      g.setDrawRange(0, Math.min(n, max) * 6);
    },
  };
}

// ---------------------------------------------------------------- tokoh

export interface Bot {
  group: Group;
  screen: Mesh;
  face: { uFace: { value: number }; uGlitch: { value: number } };
  bulb: Mesh;
}

function faceAtlas(): CanvasTexture {
  const [c, x] = canvas(768, 256);
  const draw = (i: number, kind: 0 | 1 | 2): void => {
    const ox = i * 256;
    x.fillStyle = kind === 2 ? '#3a1416' : '#d8302a';
    x.fillRect(ox, 0, 256, 256);
    x.fillStyle = 'rgba(0,0,0,.1)';
    for (let y = 0; y < 256; y += 6) x.fillRect(ox, y, 256, 2);
    x.strokeStyle = '#f7ecd6';
    x.fillStyle = '#f7ecd6';
    x.lineCap = 'round';
    x.lineWidth = 16;
    if (kind === 2) {
      for (const ex of [78, 178]) {
        x.beginPath();
        x.moveTo(ox + ex - 26, 70);
        x.lineTo(ox + ex + 26, 122);
        x.moveTo(ox + ex + 26, 70);
        x.lineTo(ox + ex - 26, 122);
        x.stroke();
      }
      x.beginPath();
      x.moveTo(ox + 62, 205);
      for (let k = 0; k < 6; k++) x.lineTo(ox + 62 + (k + 1) * 22, k % 2 ? 205 : 178);
      x.stroke();
    } else {
      for (const ex of [80, 176]) {
        if (kind === 1) {
          x.beginPath();
          x.moveTo(ox + ex - 24, 98);
          x.lineTo(ox + ex + 24, 98);
          x.stroke();
        } else {
          x.beginPath();
          x.ellipse(ox + ex, 96, 17, 24, 0, 0, 7);
          x.fill();
        }
      }
      x.lineWidth = 15;
      x.beginPath();
      x.arc(ox + 128, 140, 62, 0.15 * Math.PI, 0.85 * Math.PI);
      x.stroke();
      x.fillStyle = '#d8302a';
      x.beginPath();
      x.arc(ox + 128, 168, 22, 0, Math.PI);
      x.fill();
    }
  };
  draw(0, 0);
  draw(1, 1);
  draw(2, 2);
  return tex(c);
}

function bot(u: Uniforms): Bot {
  const p = new Parts();
  p.add(roundBox(1.7, 1.5, 1.3, 0.3), PAL.kertas2, [0, 0, 0]);
  p.add(roundBox(1.46, 1.08, 0.12, 0.08), 0x1b1414, [0, 0.02, 0.62]);
  p.add(roundBox(0.18, 0.7, 0.9, 0.06), 0x7a2a2a, [0.9, 0, 0]);
  p.add(roundBox(0.18, 0.7, 0.9, 0.06), 0x7a2a2a, [-0.9, 0, 0]);
  p.add(new CylinderGeometry(0.05, 0.05, 0.75, 8), 0x2a2222, [0.35, 1.1, 0]);
  p.add(new CylinderGeometry(0.2, 0.28, 0.14, 12), 0x2a2222, [0.35, 0.78, 0]);
  p.add(new CylinderGeometry(0.62, 0.42, 0.22, 14), 0x2a2222, [0, -0.82, 0]);
  p.add(new CylinderGeometry(0.1, 0.1, 0.24, 8), 0x7a2a2a, [-0.4, 0.8, 0.1]);
  for (const s of [-1, 1]) {
    p.add(new CylinderGeometry(0.07, 0.07, 0.7, 8), 0xb8ab92, [s * 1.1, -0.4, 0.3], [0.5, 0, s * 0.3]);
    p.add(new SphereGeometry(0.2, 10, 8), PAL.kertas2, [s * 1.2, -0.7, 0.55]);
  }
  const group = new Group();
  group.add(inked(p.build(), u, 1.5));
  const face = { uFace: { value: 0 }, uGlitch: { value: 0.15 } };
  const screen = new Mesh(
    new PlaneGeometry(1.32, 0.96),
    new ShaderMaterial({
      uniforms: { map: { value: faceAtlas() }, uTime: u.uTime, ...face },
      vertexShader: `varying vec2 vUv; void main(){ vUv=uv; gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.); }`,
      fragmentShader: `uniform sampler2D map; uniform float uFace,uGlitch,uTime; varying vec2 vUv;
        float h(float x){return fract(sin(x*91.3)*43758.5);}
        void main(){
          vec2 uv=vUv; float row=floor(uv.y*16.);
          float g=step(.9,h(row+floor(uTime*10.)))*uGlitch;
          uv.x+=g*.18*(h(row)-.5);
          vec2 a=vec2((clamp(uv.x,0.,.999)+uFace)/3.,uv.y);
          float s=.004+g*.02;
          vec3 c=vec3(texture2D(map,a+vec2(s,0.)).r,texture2D(map,a).g,texture2D(map,a-vec2(s,0.)).b);
          c*=(.93+.07*sin(vUv.y*200.+uTime*8.))*(1.12+.08*sin(uTime*3.))+g*.2;
          gl_FragColor=vec4(c,1.);
        }`,
    }),
  );
  screen.position.set(0, 0.02, 0.75);
  const bulb = new Mesh(new SphereGeometry(0.14, 10, 8), new MeshBasicMaterial({ color: 0xff3b30 }));
  bulb.position.set(0.35, 1.55, 0);
  group.add(screen, bulb);
  return { group, screen, face, bulb };
}

export interface Detective {
  group: Group;
}

function detective(u: Uniforms): Detective {
  const coat = 0x2c2222;
  const p = new Parts();
  for (const s of [-1, 1]) {
    p.add(new CylinderGeometry(0.1, 0.09, 0.8, 8), 0x1a1414, [s * 0.13, 0.4, 0]);
    p.add(new BoxGeometry(0.18, 0.09, 0.32), 0x141010, [s * 0.13, 0.05, 0.07]);
  }
  p.add(new CylinderGeometry(0.3, 0.54, 1.15, 10), coat, [0, 0.93, 0]);
  p.add(new BoxGeometry(0.1, 1.0, 0.05), 0x0e0a0a, [0, 0.92, 0.47]);
  p.add(new CylinderGeometry(0.36, 0.39, 0.08, 10), 0x141010, [0, 1.02, 0]);
  p.add(new BoxGeometry(0.1, 0.07, 0.04), 0xd8cdb4, [0, 1.02, 0.4]);
  p.add(new SphereGeometry(0.33, 10, 8), coat, [0, 1.5, 0], [0, 0, 0], [1.15, 0.5, 0.85]);
  for (const s of [-1, 1]) {
    p.add(new BoxGeometry(0.1, 0.34, 0.3), 0x1e1717, [s * 0.18, 1.64, 0.06], [0, 0, -s * 0.35]);
    p.add(new CylinderGeometry(0.1, 0.09, 0.72, 8), coat, [s * 0.4, 1.12, 0], [0, 0, s * 0.1]);
  }
  p.add(new BoxGeometry(0.5, 0.32, 0.1), 0x1e1717, [0, 1.66, -0.14]);
  p.add(new BoxGeometry(0.12, 0.36, 0.05), PAL.merah, [0, 1.38, 0.34], [0.12, 0, 0]);
  p.add(new CylinderGeometry(0.1, 0.12, 0.14, 8), 0x3a2c2c, [0, 1.68, 0]);
  p.add(new SphereGeometry(0.2, 12, 10), 0x4a3836, [0, 1.76, 0.02]);
  p.add(new CylinderGeometry(0.46, 0.46, 0.04, 16), 0x181212, [0, 1.9, 0.02]);
  p.add(new CylinderGeometry(0.21, 0.27, 0.3, 12), 0x181212, [0, 2.04, 0.02]);
  p.add(new CylinderGeometry(0.275, 0.275, 0.07, 12), PAL.merah, [0, 1.95, 0.02]);
  p.add(new CylinderGeometry(0.08, 0.08, 0.55, 8), coat, [0.36, 1.1, 0.22], [-1.2, 0, 0]);
  p.add(new SphereGeometry(0.075, 8, 6), 0x4a3836, [0.34, 1.2, 0.52]);
  const group = new Group();
  const body = inked(p.build(), u, 1.5);
  group.add(body);
  const gl = new Parts();
  for (const s of [-1, 1]) gl.add(new BoxGeometry(0.085, 0.02, 0.02), 0xf2e8d5, [s * 0.075, 1.76, 0.215]);
  gl.add(new BoxGeometry(0.03, 0.03, 0.03), 0xff3b30, [0.06, 1.66, 0.2]);
  gl.add(new BoxGeometry(0.2, 0.28, 0.03), 0xf2e8d5, [0.34, 1.22, 0.6], [-0.4, 0, 0]);
  const gg = gl.build();
  group.add(new Mesh(gg, new MeshBasicMaterial({ vertexColors: true })));
  group.scale.setScalar(1.7);
  return { group };
}

export interface Canary {
  group: Group;
  wingL: Group;
  wingR: Group;
  wallet: Group;
}

function walletGeo(): BufferGeometry {
  const p = new Parts();
  p.add(roundBox(0.84, 0.58, 0.2, 0.06, 3), 0xb23030);
  p.add(roundBox(0.88, 0.24, 0.24, 0.05, 3), 0xd8cdb4, [0, 0.2, 0]);
  p.add(new CylinderGeometry(0.15, 0.15, 0.05, 16), 0xf2e8d5, [0.12, -0.08, 0.11], [Math.PI / 2, 0, 0]);
  p.add(new BoxGeometry(0.11, 0.11, 0.04), 0x141010, [0.12, -0.08, 0.14], [0, 0, Math.PI / 4]);
  p.add(new CylinderGeometry(0.06, 0.06, 0.06, 10), 0xf2e8d5, [0, 0.02, 0.13], [Math.PI / 2, 0, 0]);
  return p.build();
}

function canary(u: Uniforms): Canary {
  const Y = PAL.kenari;
  const p = new Parts();
  p.add(new SphereGeometry(0.3, 12, 10), Y, [0, 0, 0], [0, 0, 0], [1, 0.88, 1.25]);
  p.add(new SphereGeometry(0.2, 12, 10), Y, [0, 0.2, 0.34]);
  p.add(new ConeGeometry(0.07, 0.2, 6), 0xd9822b, [0, 0.17, 0.57], [Math.PI / 2, 0, 0]);
  p.add(new BoxGeometry(0.22, 0.05, 0.4), 0xc79a1e, [0, 0.0, -0.45], [-0.3, 0, 0]);
  p.add(new SphereGeometry(0.045, 6, 6), 0x141010, [0.1, 0.25, 0.5]);
  p.add(new SphereGeometry(0.045, 6, 6), 0x141010, [-0.1, 0.25, 0.5]);
  const group = new Group();
  group.add(inked(p.build(), u, 1.8));
  const wing = (s: number): Group => {
    const wp = new Parts();
    wp.add(new SphereGeometry(0.22, 8, 6), 0xe3b420, [s * 0.24, 0, -0.02], [0, 0, 0], [1.1, 0.22, 0.8]);
    const w = inked(wp.build(), u, 1.5);
    const holder = new Group();
    holder.position.set(s * 0.2, 0.1, 0);
    holder.add(w);
    return holder;
  };
  const wingL = wing(-1);
  const wingR = wing(1);
  const wallet = new Group();
  const sp = new Parts();
  for (const s of [-1, 1]) sp.add(new CylinderGeometry(0.012, 0.012, 0.35, 4), 0x141010, [s * 0.09, -0.25, 0]);
  wallet.add(inked(walletGeo(), u, 1.5), new Mesh(sp.build(), toonMaterial(u)));
  wallet.position.set(0, -0.7, 0);
  group.add(wingL, wingR, wallet);
  group.scale.setScalar(1.2);
  return { group, wingL, wingR, wallet };
}

export interface Stamp {
  group: Group;
  mark: Mesh;
}

function stamp(u: Uniforms): Stamp {
  const p = new Parts();
  p.add(roundBox(2.9, 1.35, 0.34, 0.1, 4), PAL.merah, [0, 0, 0]);
  p.add(new BoxGeometry(2.7, 1.15, 0.1), 0x7a1c1a, [0, 0, 0.2]);
  p.add(new CylinderGeometry(0.26, 0.34, 1.0, 12), 0x3a2420, [0, 0, 0.7], [Math.PI / 2, 0, 0]);
  p.add(new SphereGeometry(0.5, 12, 10), PAL.darah, [0, 0, 1.35]);
  const group = new Group();
  group.add(inked(p.build(), u, 2));
  const [c, x] = canvas(512, 256);
  x.fillStyle = '#f2e8d5';
  x.beginPath();
  x.roundRect(8, 8, 496, 240, 26);
  x.fill();
  x.strokeStyle = '#c82924';
  x.lineWidth = 12;
  x.strokeRect(26, 26, 460, 204);
  x.lineWidth = 4;
  x.strokeRect(40, 40, 432, 176);
  text(x, 'BAHAYA', 256, 138, 160, '#c82924');
  x.globalCompositeOperation = 'destination-out';
  const r = rng(3);
  for (let i = 0; i < 260; i++) {
    x.globalAlpha = 0.5 + r() * 0.5;
    x.beginPath();
    x.arc(r() * 512, r() * 256, 0.8 + r() * 3, 0, 7);
    x.fill();
  }
  const mark = new Mesh(new PlaneGeometry(2.3, 1.15), new MeshBasicMaterial({ map: tex(c), transparent: true, depthWrite: false }));
  mark.position.set(0, 2.32, 1.15);
  mark.rotation.z = -0.1;
  return { group, mark };
}

// ---------------------------------------------------------------- kartu, ponsel, SFX

export interface Cards {
  group: Group;
  cards: Mesh[];
  mats: MeshBasicMaterial[];
  scan: Mesh;
}

const LABELS: [string, string][] = [
  ['T1', 'SAPAAN'],
  ['T2', 'VERIFIKASI'],
  ['T3', 'PERINTAH'],
  ['T4', 'UNTUNG'],
  ['T5', 'LINK'],
];

function cardTexture(code: string, label: string): CanvasTexture {
  const [c, x] = canvas(512, 368);
  for (let h = 0; h < 2; h++) {
    const ox = h * 256;
    const lit = h === 1;
    x.fillStyle = lit ? '#c82924' : '#1b1414';
    x.fillRect(ox, 0, 256, 368);
    x.strokeStyle = '#141010';
    x.lineWidth = 12;
    x.strokeRect(ox + 6, 6, 244, 356);
    x.strokeStyle = lit ? '#f2e8d5' : '#7c6a5c';
    x.lineWidth = 5;
    x.strokeRect(ox + 20, 20, 216, 328);
    text(x, code, ox + 128, 140, 140, lit ? '#f2e8d5' : '#8a7868');
    x.fillStyle = lit ? '#f2e8d5' : '#7c6a5c';
    x.fillRect(ox + 52, 210, 152, 5);
    text(x, label, ox + 128, 268, label.length > 8 ? 38 : 46, lit ? '#f2e8d5' : '#8a7868');
  }
  return tex(c);
}

function cards(): Cards {
  const group = new Group();
  const list: Mesh[] = [];
  const mats: MeshBasicMaterial[] = [];
  LABELS.forEach(([code, label]) => {
    const t = cardTexture(code, label);
    t.repeat.set(0.5, 1);
    const m = new MeshBasicMaterial({ map: t, side: DoubleSide, transparent: true });
    const mesh = new Mesh(new PlaneGeometry(1.45, 2.08), m);
    group.add(mesh);
    list.push(mesh);
    mats.push(m);
  });
  const scan = new Mesh(
    new RingGeometry(2.1, 2.3, 48).rotateX(-Math.PI / 2),
    new MeshBasicMaterial({ color: 0xff3b30, transparent: true, opacity: 0.8, blending: AdditiveBlending, depthWrite: false, side: DoubleSide }),
  );
  return { group, cards: list, mats, scan };
}

function phone(u: Uniforms): Group {
  const p = new Parts();
  p.add(roundBox(2.0, 3.7, 0.2, 0.22), 0x1b1414, [0, 0, 0]);
  const g = new Group();
  g.add(inked(p.build(), u, 2));
  const [c, x] = canvas(512, 960);
  x.fillStyle = '#17100f';
  x.fillRect(0, 0, 512, 960);
  x.fillStyle = '#c82924';
  x.fillRect(0, 0, 512, 120);
  text(x, 'BOT CUAN AI', 256, 64, 64, '#f2e8d5');
  x.fillStyle = '#f2e8d5';
  x.beginPath();
  x.roundRect(34, 170, 430, 330, 34);
  x.fill();
  x.beginPath();
  x.moveTo(60, 500);
  x.lineTo(46, 548);
  x.lineTo(110, 500);
  x.fill();
  const lines = ['Halo kak!', 'Bot trading AI,', 'dijamin untung', '10%/hari'];
  lines.forEach((l, i) => text(x, l, 249, 232 + i * 70, i === 3 ? 74 : 56, i === 3 ? '#c82924' : '#141010'));
  x.fillStyle = '#c82924';
  x.beginPath();
  x.moveTo(256, 590);
  x.lineTo(340, 720);
  x.lineTo(172, 720);
  x.fill();
  text(x, 'x10', 256, 800, 120, '#f2e8d5', '#141010', 10);
  const scr = new Mesh(new PlaneGeometry(1.8, 3.38), new MeshBasicMaterial({ map: tex(c) }));
  scr.position.z = 0.11;
  const gl = glow(0xc82924, 5, 6, 0.55);
  gl.position.z = -0.3;
  g.add(scr, gl);
  return g;
}

function sfx(label: string, w = 3.4): Mesh {
  const [c, x] = canvas(512, 256);
  const r = rng(label.length * 7);
  const pts: [number, number][] = [];
  for (let i = 0; i < 20; i++) {
    const a = (i / 20) * Math.PI * 2;
    const rr = i % 2 ? 0.62 : 1;
    pts.push([256 + Math.cos(a) * 240 * rr * (0.9 + r() * 0.15), 128 + Math.sin(a) * 112 * rr * (0.9 + r() * 0.15)]);
  }
  x.beginPath();
  pts.forEach(([px, py], i) => (i ? x.lineTo(px, py) : x.moveTo(px, py)));
  x.closePath();
  x.fillStyle = '#c82924';
  x.strokeStyle = '#141010';
  x.lineWidth = 12;
  x.lineJoin = 'round';
  x.stroke();
  x.fill();
  text(x, label, 256, 132, label.length > 6 ? 92 : 112, '#f2e8d5', '#141010', 14);
  const m = new Mesh(
    new PlaneGeometry(w, w / 2),
    new MeshBasicMaterial({ map: tex(c), transparent: true, depthTest: false, depthWrite: false }),
  );
  m.renderOrder = 20;
  return m;
}

// ---------------------------------------------------------------- dunia

export interface World {
  scene: Scene;
  sky: Mesh;
  rain: Rain;
  bot: Bot;
  detective: Detective;
  canary: Canary;
  wallet2: Group;
  trail: Points;
  trailPts: Vector3[];
  stamp: Stamp;
  cards: Cards;
  phone: Group;
  signs: Group[];
  sfx: { tok: Mesh; hap: Mesh; kosong: Mesh; krak: Mesh };
  scanGlow: Mesh;
}

export const tick = (): Promise<void> => new Promise((r) => setTimeout(r));

export async function buildWorld(u: Uniforms, rainMax: number): Promise<World> {
  try {
    await document.fonts.load(`48px Bangers`);
  } catch {
    /* pakai font cadangan */
  }
  const scene = new Scene();
  const sk = sky();
  await tick();
  scene.add(sk, ground(u), city(u));
  await tick();
  const signs = [
    [sign('TRADING AI', 3.6), -6.3, 6.2, -2.5, 0.55],
    [sign('CUAN 10%', 3.4), 6.3, 5.2, -8.5, -0.5],
    [sign('BOT 24 JAM', 3.2), -6.4, 4.2, -13, 0.5],
  ] as const;
  for (const [s, x, y, z, ry] of signs) {
    s.position.set(x, y, z);
    s.rotation.y = ry;
    scene.add(s);
  }
  await tick();
  const l = lamp(u);
  l.position.set(-4.8 - 1.45, 0, 4.2);
  scene.add(l);
  const r = rain(rainMax, u);
  await tick();
  const b = bot(u);
  await tick();
  b.group.position.set(0, 2.3, 0);
  const det = detective(u);
  await tick();
  const can = canary(u);
  await tick();
  const w2 = new Group();
  w2.add(inked(walletGeo(), u, 1.5));
  const st = stamp(u);
  await tick();
  const cd = cards();
  await tick();
  const ph = phone(u);
  await tick();
  const tok = sfx('TOK TOK');
  const hap = sfx('HAP!', 2.8);
  const kosong = sfx('KOSONG!', 3.8);
  const krak = sfx('KRAK!', 3.6);
  const sg = glow(0xff3b30, 6, 6, 0.35);
  sg.position.set(0, 2.4, 0.5);
  const trailPts: Vector3[] = Array.from({ length: 120 }, () => new Vector3());
  const trail = new Points(
    new BufferGeometry().setFromPoints(trailPts),
    new PointsMaterial({ color: 0xff3b30, size: 5, sizeAttenuation: false, transparent: true }),
  );
  scene.add(b.group, det.group, can.group, w2, st.group, st.mark, cd.group, cd.scan, ph, tok, hap, kosong, krak, r.mesh, trail, sg);
  scene.traverse((o: Object3D) => {
    o.frustumCulled = false;
  });
  return {
    scene,
    sky: sk,
    rain: r,
    bot: b,
    detective: det,
    canary: can,
    wallet2: w2,
    trail,
    trailPts,
    stamp: st,
    cards: cd,
    phone: ph,
    signs: signs.map((s) => s[0]),
    sfx: { tok, hap, kosong, krak },
    scanGlow: sg,
  };
}
