// Satu pass pasca-proses: halftone di area gelap + vinyet + sedikit grain + kilat merah.
import { BufferAttribute, BufferGeometry, LinearFilter, Mesh, OrthographicCamera, Scene, ShaderMaterial, WebGLRenderTarget, type Camera, type WebGLRenderer } from 'three';

export interface Post {
  uniforms: { uFlash: { value: number } };
  resize(w: number, h: number, dpr: number): void;
  render(r: WebGLRenderer, scene: Scene, cam: Camera, time: number): void;
}

export function createPost(): Post {
  const rt = new WebGLRenderTarget(2, 2, { minFilter: LinearFilter, magFilter: LinearFilter, depthBuffer: true, stencilBuffer: false });
  const g = new BufferGeometry();
  g.setAttribute('position', new BufferAttribute(new Float32Array([-1, -1, 0, 3, -1, 0, -1, 3, 0]), 3));
  const uniforms = {
    tMap: { value: rt.texture },
    uRes: { value: [2, 2] as [number, number] },
    uTime: { value: 0 },
    uFlash: { value: 0 },
    uCell: { value: 4.5 },
  };
  const mat = new ShaderMaterial({
    uniforms,
    depthTest: false,
    depthWrite: false,
    vertexShader: `varying vec2 vUv; void main(){ vUv=position.xy*.5+.5; gl_Position=vec4(position.xy,0.,1.); }`,
    fragmentShader: `uniform sampler2D tMap; uniform vec2 uRes; uniform float uTime,uFlash,uCell; varying vec2 vUv;
      float hash(vec2 p){ p=fract(p*vec2(123.34,456.21)); p+=dot(p,p+45.32); return fract(p.x*p.y); }
      void main(){
        vec3 c=texture2D(tMap,vUv).rgb;
        float lum=dot(c,vec3(.299,.587,.114));
        vec2 fc=gl_FragCoord.xy/uCell;
        vec2 q=mat2(.7071,-.7071,.7071,.7071)*fc;
        float d=length(fract(q)-.5);
        float sh=smoothstep(.5,.14,lum)*smoothstep(.0,.05,lum);
        float dot_=smoothstep(sh*.62+.06,sh*.62-.1,d)*step(.02,sh);
        c=mix(c,c*.35+vec3(.02,.008,.01),dot_*.85);
        c=mix(c,floor(c*7.+.5)/7.,.25);
        vec2 p=(vUv-.5)*vec2(uRes.x/uRes.y,1.);
        c*=1.-smoothstep(.35,.95,length(p))*.7;
        c+=(hash(gl_FragCoord.xy+fract(uTime)*91.)-.5)*.05;
        c+=vec3(.8,.14,.12)*uFlash;
        gl_FragColor=vec4(c,1.);
      }`,
  });
  const quad = new Mesh(g, mat);
  quad.frustumCulled = false;
  const scene = new Scene();
  scene.add(quad);
  const cam = new OrthographicCamera(-1, 1, 1, -1, 0, 1);
  return {
    uniforms,
    resize(w, h, dpr) {
      rt.setSize(Math.max(2, Math.round(w * dpr)), Math.max(2, Math.round(h * dpr)));
      uniforms.uRes.value = [rt.width, rt.height];
      uniforms.uCell.value = 4.5 * Math.max(1, dpr);
    },
    render(r, s, c, time) {
      uniforms.uTime.value = time;
      r.setRenderTarget(rt);
      r.render(s, c);
      r.setRenderTarget(null);
      r.render(scene, cam);
    },
  };
}
