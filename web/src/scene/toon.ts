// Material toon 3 tingkat + garis tinta (inverted hull) + utilitas penggabung geometri.
import {
  BackSide,
  BufferAttribute,
  BufferGeometry,
  Euler,
  Matrix4,
  Quaternion,
  ShaderMaterial,
  Vector2,
  Vector3,
  type IUniform,
} from 'three';

export const PAL = { kertas: 0xf2e8d5, kertas2: 0xd8cdb4, darah: 0x592223, merah: 0xc82924, tinta: 0x141010, kenari: 0xf2c230 };

/** Hex sRGB -> rgb mentah 0..1 (manajemen warna dimatikan, semua shader bekerja di ruang tampilan). */
export const rgb = (hex: number): [number, number, number] => [((hex >> 16) & 255) / 255, ((hex >> 8) & 255) / 255, (hex & 255) / 255];

export interface Uniforms {
  [k: string]: IUniform;
  uTime: IUniform<number>;
  uRes: IUniform<Vector2>;
  uThick: IUniform<number>;
  uKey: IUniform<Vector3>;
  uRedPos: IUniform<Vector3>;
  uRedAmt: IUniform<number>;
  uDanger: IUniform<number>;
  uLamp: IUniform<Vector3>;
}

export function createUniforms(): Uniforms {
  return {
    uTime: { value: 0 },
    uRes: { value: new Vector2(1, 1) },
    uThick: { value: 2.4 },
    uKey: { value: new Vector3(-0.55, 0.7, 0.45).normalize() },
    uRedPos: { value: new Vector3(0, 2.4, 2.5) },
    uRedAmt: { value: 1 },
    uDanger: { value: 0 },
    uLamp: { value: new Vector3(-4.8, 7, 4.2) },
  };
}

export const COMMON = /* glsl */ `
uniform float uTime; uniform vec3 uKey; uniform vec3 uRedPos; uniform float uRedAmt; uniform float uDanger; uniform vec3 uLamp;
float hash(vec2 p){ p=fract(p*vec2(123.34,456.21)); p+=dot(p,p+45.32); return fract(p.x*p.y); }
vec3 haze(vec3 c, vec3 w){
  float d=distance(w,cameraPosition);
  float f=smoothstep(16.,70.,d);
  float h=smoothstep(0.,14.,w.y)*.35;
  return mix(c, vec3(.17,.075,.085)+vec3(.05,.02,.02)*uDanger, clamp(f-h*f,0.,1.));
}
`;

const TOON_VS = /* glsl */ `
varying vec3 vN; varying vec3 vC; varying vec3 vW;
void main(){
  vec4 w=modelMatrix*vec4(position,1.);
  vW=w.xyz; vN=normalize(mat3(modelMatrix)*normal); vC=color;
  gl_Position=projectionMatrix*viewMatrix*w;
}`;

const TOON_FS = /* glsl */ `
varying vec3 vN; varying vec3 vC; varying vec3 vW;
${COMMON}
void main(){
  vec3 n=normalize(vN);
  float l=dot(n,uKey);
  float t=l<-.15?0.:(l<.3?.5:1.);
  vec3 col=mix(vC*vec3(.30,.17,.21),vC,t);
  col+=t*t*vec3(.07,.08,.12);
  vec3 toR=uRedPos-vW; float dR=length(toR);
  float rl=dot(n,toR/dR);
  float rs=step(.62,rl)*(1.-smoothstep(4.,11.,dR))*uRedAmt;
  col=mix(col,col*.45+vec3(.6,.11,.09),rs*.6);
  vec3 v=normalize(cameraPosition-vW);
  float rim=step(.74,1.-max(dot(n,v),0.));
  col+=rim*vec3(.5,.5,.6)*.16*(.4+t);
  col=mix(col,col*vec3(1.1,.75,.75),uDanger*.35);
  gl_FragColor=vec4(haze(col,vW),1.);
}`;

const HULL_VS = /* glsl */ `
attribute vec3 hn;
uniform vec2 uRes; uniform float uThick; uniform float uScale;
varying vec3 vW;
void main(){
  mat4 m=modelMatrix;
  #ifdef USE_INSTANCING
    m=modelMatrix*instanceMatrix;
  #endif
  vec4 w=m*vec4(position,1.);
  vW=w.xyz;
  vec4 p=projectionMatrix*viewMatrix*w;
  vec4 pn=projectionMatrix*viewMatrix*vec4(normalize(mat3(m)*hn),0.);
  vec2 d=pn.xy; float dl=length(d);
  if(dl>1e-5) p.xy+=d/dl*uThick*uScale*2./uRes*p.w*.5;
  gl_Position=p;
}`;

const HULL_FS = /* glsl */ `
varying vec3 vW;
${COMMON}
void main(){ gl_FragColor=vec4(haze(vec3(.055,.04,.045),vW)*.9,1.); }`;

export function toonMaterial(u: Uniforms): ShaderMaterial {
  return new ShaderMaterial({ vertexShader: TOON_VS, fragmentShader: TOON_FS, uniforms: u, vertexColors: true });
}

/** Garis tinta; scale mengalikan tebal dasar (px). */
export function hullMaterial(u: Uniforms, scale = 1): ShaderMaterial {
  return new ShaderMaterial({
    vertexShader: HULL_VS,
    fragmentShader: HULL_FS,
    uniforms: { ...u, uScale: { value: scale } },
    side: BackSide,
  });
}

const BUILDING_VS = /* glsl */ `
attribute vec2 aSeed; varying vec3 vN; varying vec3 vW; varying vec2 vS;
void main(){
  mat4 m=modelMatrix*instanceMatrix;
  vec4 w=m*vec4(position,1.);
  vW=w.xyz; vS=aSeed;
  vN=normalize(mat3(m)*normal);
  gl_Position=projectionMatrix*viewMatrix*w;
}`;

const BUILDING_FS = /* glsl */ `
varying vec3 vN; varying vec3 vW; varying vec2 vS;
${COMMON}
void main(){
  vec3 n=normalize(vN);
  float l=dot(n,uKey);
  float t=l<-.1?0.:(l<.35?.5:1.);
  vec3 base=mix(vec3(.075,.06,.07),vec3(.2,.085,.095),vS.x);
  vec3 col=mix(base*.55,base*1.35,t);
  if(abs(n.y)<.5){
    vec2 uv=abs(n.x)>.5?vec2(vW.z,vW.y):vec2(vW.x,vW.y);
    vec2 g=uv/vec2(1.7,2.3); vec2 id=floor(g); vec2 f=fract(g);
    float win=smoothstep(.16,.24,f.x)*smoothstep(.84,.76,f.x)*smoothstep(.18,.26,f.y)*smoothstep(.84,.76,f.y);
    win*=1.-smoothstep(30.,55.,distance(vW,cameraPosition))*.8;
    float h=hash(id+vS*37.+n.xz*3.);
    float lit=step(.76,h);
    vec3 wc=h>.93?vec3(.78,.16,.14):vec3(.95,.86,.66)*(.7+.3*hash(id+9.));
    col=mix(col,col*1.9+.03,win*(1.-lit));
    col=mix(col,wc,win*lit*.95);
  }
  col+=vec3(.55,.09,.08)*smoothstep(13.,2.,distance(vW,uRedPos))*.16*uRedAmt;
  col+=vec3(.5,.07,.06)*smoothstep(7.,0.,vW.y)*.14;
  col=mix(col,col*vec3(1.1,.8,.8),uDanger*.3);
  gl_FragColor=vec4(haze(col,vW),1.);
}`;

export function buildingMaterial(u: Uniforms): ShaderMaterial {
  return new ShaderMaterial({ vertexShader: BUILDING_VS, fragmentShader: BUILDING_FS, uniforms: u });
}

/** Penggabung bagian primitif ke satu geometri dengan warna per-vertex dan normal garis. */
export class Parts {
  private pos: number[] = [];
  private nor: number[] = [];
  private col: number[] = [];
  private m = new Matrix4();
  private q = new Quaternion();
  private e = new Euler();
  private v = new Vector3();
  private s = new Vector3();

  add(
    geo: BufferGeometry,
    color: number,
    p: [number, number, number] = [0, 0, 0],
    r: [number, number, number] = [0, 0, 0],
    sc: [number, number, number] = [1, 1, 1],
  ): this {
    const g = geo.index ? geo.toNonIndexed() : geo;
    this.e.set(r[0], r[1], r[2]);
    this.q.setFromEuler(this.e);
    this.m.compose(this.v.set(p[0], p[1], p[2]), this.q, this.s.set(sc[0], sc[1], sc[2]));
    g.applyMatrix4(this.m);
    const pa = g.getAttribute('position').array;
    const na = g.getAttribute('normal').array;
    const [cr, cg, cb] = rgb(color);
    for (let i = 0; i < pa.length; i += 3) {
      this.pos.push(pa[i]!, pa[i + 1]!, pa[i + 2]!);
      this.nor.push(na[i]!, na[i + 1]!, na[i + 2]!);
      this.col.push(cr, cg, cb);
    }
    return this;
  }

  build(): BufferGeometry {
    const g = new BufferGeometry();
    g.setAttribute('position', new BufferAttribute(new Float32Array(this.pos), 3));
    g.setAttribute('normal', new BufferAttribute(new Float32Array(this.nor), 3));
    g.setAttribute('color', new BufferAttribute(new Float32Array(this.col), 3));
    smoothHull(g);
    return g;
  }
}

/** Normal halus per posisi (vertex yang sama digabung) untuk cangkang garis tinta yang tertutup. */
export function smoothHull(g: BufferGeometry): void {
  const p = g.getAttribute('position').array;
  const n = g.getAttribute('normal').array;
  const acc = new Map<string, [number, number, number]>();
  const key = (i: number): string => `${Math.round(p[i]! * 500)},${Math.round(p[i + 1]! * 500)},${Math.round(p[i + 2]! * 500)}`;
  for (let i = 0; i < p.length; i += 3) {
    const k = key(i);
    const a = acc.get(k) ?? [0, 0, 0];
    a[0] += n[i]!;
    a[1] += n[i + 1]!;
    a[2] += n[i + 2]!;
    acc.set(k, a);
  }
  const hn = new Float32Array(p.length);
  for (let i = 0; i < p.length; i += 3) {
    const a = acc.get(key(i))!;
    const l = Math.hypot(a[0], a[1], a[2]) || 1;
    hn[i] = a[0] / l;
    hn[i + 1] = a[1] / l;
    hn[i + 2] = a[2] / l;
  }
  g.setAttribute('hn', new BufferAttribute(hn, 3));
}
