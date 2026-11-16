// Renderer, kamera, loop, dan animasi adegan yang dibaca dari progres scroll.
import { ColorManagement, LinearSRGBColorSpace, PerspectiveCamera, Vector3, WebGLRenderer } from 'three';
import { buildWorld, tick, type World } from './assets';
import { createPost } from './post';
import { createQuality, settingsFor, type Settings } from './quality';
import { createSound } from './sound';
import { CUES, T, clamp01, cuesBetween, poseAt, shiftAt, span, type Cue, type Pose } from './story';
import { createUniforms } from './toon';

ColorManagement.enabled = false;

const ease = (t: number): number => t * t * (3 - 2 * t);
const back = (t: number): number => {
  const c = 1.9;
  const x = t - 1;
  return 1 + (c + 1) * x * x * x + c * x * x;
};
const lerp = (a: number, b: number, t: number): number => a + (b - a) * t;

export async function start(root: HTMLElement): Promise<void> {
  const stage = root.querySelector<HTMLElement>('.adegan');
  const canvas = root.querySelector<HTMLCanvasElement>('.adegan canvas');
  if (!stage || !canvas) return;
  const mobile = matchMedia('(max-width: 760px), (pointer: coarse)').matches;
  const env = { devicePixelRatio: window.devicePixelRatio || 1, mobile };

  let renderer: WebGLRenderer;
  try {
    renderer = new WebGLRenderer({ canvas, antialias: false, powerPreference: 'high-performance', alpha: false, stencil: false });
  } catch {
    return;
  }
  renderer.outputColorSpace = LinearSRGBColorSpace;
  renderer.setClearColor(0x141010, 1);

  const U = createUniforms();
  const world: World = await buildWorld(U, 1800);
  const camera = new PerspectiveCamera(46, 1, 0.1, 160);
  const post = createPost();
  // Rasterisasi perangkat lunak (tanpa GPU) jauh lebih lambat: mulai dari level rendah supaya tidak tersendat dulu.
  let soft = false;
  try {
    const gl = renderer.getContext();
    const ext = gl.getExtension('WEBGL_debug_renderer_info');
    soft = !!ext && /swiftshader|llvmpipe|software/i.test(String(gl.getParameter(ext.UNMASKED_RENDERER_WEBGL)));
  } catch {
    /* abaikan */
  }
  const quality = createQuality(soft ? 1 : 3);
  const sound = createSound();
  const pose: Pose = { pos: [0, 0, 0], look: [0, 0, 0], fov: 46 };
  const shift = { x: 0, y: 0 };
  const lookAt = new Vector3();
  const sky = world.sky.material as unknown as { uniforms: { uDanger: { value: number } } };

  // ---- ukuran dan kualitas
  let cfg: Settings = settingsFor(quality.level, env);
  let W = 1;
  let H = 1;
  let usePost = true;
  let curDpr = 0;
  let curW = 0;
  let curH = 0;
  const applyQuality = (): void => {
    cfg = settingsFor(quality.level, env);
    if (cfg.dpr !== curDpr || W !== curW || H !== curH) {
      curDpr = cfg.dpr;
      curW = W;
      curH = H;
      renderer.setPixelRatio(cfg.dpr);
      renderer.setSize(W, H, false);
      U.uRes.value.set(W * cfg.dpr, H * cfg.dpr);
      U.uThick.value = 2.2 * cfg.dpr;
      post.resize(W, H, cfg.dpr);
    }
    world.rain.setCount(cfg.rain);
    usePost = cfg.post;
    root.dataset.level = String(quality.level);
  };
  let top = 0;
  let total = 1;
  const measure = (): void => {
    W = Math.max(1, stage.clientWidth);
    H = Math.max(1, stage.clientHeight);
    top = root.getBoundingClientRect().top + window.scrollY;
    total = Math.max(1, root.offsetHeight - H);
    camera.aspect = W / H;
    applyQuality();
  };

  // ---- jalur trail (statis)
  const P0 = new Vector3(-3.8, 3.4, 2.8);
  const P1 = new Vector3(-1.6, 4.3, 2.4);
  const P2 = new Vector3(0, 2.5, 1.5);
  const P3 = new Vector3(-4, 5.6, 2.4);
  const WALLET_END = new Vector3(-1.3, 0.28, 2.3);
  const bez = (t: number, out: Vector3): Vector3 => {
    const a = 1 - t;
    return out.set(a * a * P0.x + 2 * a * t * P1.x + t * t * P2.x, a * a * P0.y + 2 * a * t * P1.y + t * t * P2.y, a * a * P0.z + 2 * a * t * P1.z + t * t * P2.z);
  };
  const tp = world.trailPts;
  const n1 = Math.round(tp.length * 0.62);
  tp.forEach((v, i) => {
    if (i < n1) bez(i / (n1 - 1), v);
    else {
      const t = (i - n1) / (tp.length - n1 - 1);
      v.set(lerp(P2.x, WALLET_END.x, t), lerp(2.2, WALLET_END.y, t) + Math.sin(Math.PI * t) * 1.2, lerp(P2.z, WALLET_END.z, t));
    }
  });
  world.trail.geometry.setFromPoints(tp);

  const tmp = new Vector3();
  let shake = 0;
  let flash = 0;

  const placeBoard = (m: { visible: boolean; scale: { setScalar(n: number): void }; position: Vector3; quaternion: { copy(q: unknown): void } }, p: number, a: number, b: number): void => {
    const on = p >= a && p <= b;
    m.visible = on;
    if (!on) return;
    const pop = back(clamp01((p - a) / 0.02));
    const out = 1 - ease(clamp01((p - (b - 0.015)) / 0.015));
    m.scale.setScalar(Math.max(0.001, pop * out));
    m.quaternion.copy(camera.quaternion);
  };

  // Di HP kartu bab ada di pita bawah; saat bergeser naik melewati subjek ia dipudarkan supaya bot tidak tertutup.
  const panels = [...root.querySelectorAll<HTMLElement>('.bab .panel')];
  const fade = new Float32Array(panels.length).fill(1);
  const fadePanels = (portrait: boolean): void => {
    const y = window.scrollY - top;
    panels.forEach((el, i) => {
      const d = (y - i * H) / H;
      const op = portrait ? Math.max(0, Math.min(1, 1 - (d - 0.03) / 0.17)) : 1;
      if (Math.abs(op - fade[i]!) > 0.02) {
        fade[i] = op;
        el.style.opacity = op >= 0.99 ? '' : op.toFixed(2);
        el.style.pointerEvents = op < 0.3 ? 'none' : '';
      }
    });
  };

  const animate = (p: number, t: number, dt: number): void => {
    const w = world;
    U.uTime.value = t;
    const stamped = ease(span(p, [CUES.stamp, CUES.stamp + 0.06]));
    U.uDanger.value = stamped;
    sky.uniforms.uDanger.value = stamped;
    U.uRedAmt.value = 0.86 + 0.12 * Math.sin(t * 2.3) + (Math.sin(t * 37) > 0.96 ? -0.35 : 0) + stamped * 0.4;
    flash *= Math.exp(-dt * 6);
    shake *= Math.exp(-dt * 5);
    post.uniforms.uFlash.value = flash;

    // ponsel melayang (bab 1)
    const out = ease(span(p, T.phoneOut));
    w.phone.visible = out < 1;
    w.phone.position.set(-2.2, 3.7 + Math.sin(t * 1.3) * 0.18 + out * 2, 5.2 - out * 3);
    w.phone.rotation.set(0.05 * Math.sin(t * 0.8), -0.2 + Math.sin(t * 0.6) * 0.22, 0.05 * Math.sin(t));
    w.phone.scale.setScalar(Math.max(0.001, 1 - out));

    // detektif (bab 2)
    const din = ease(span(p, T.detectiveIn));
    const d = w.detective.group;
    d.visible = p > T.detectiveIn[0] - 0.01 && p < 0.84;
    const walking = din > 0 && din < 1;
    d.position.set(lerp(-12, -4.4, din), walking ? Math.abs(Math.sin(t * 9)) * 0.07 : Math.sin(t * 1.5) * 0.015, 2.8);
    d.rotation.set(0, lerp(1.5, 0.95, din), walking ? Math.sin(t * 9) * 0.03 : 0);

    // bot
    const b = w.bot;
    const lunge = Math.sin(Math.PI * span(p, [0.735, 0.775]));
    b.group.position.set(0, 2.3 + Math.sin(t * 1.6) * 0.12, lunge * 0.4);
    b.group.rotation.y = Math.sin(t * 0.7) * 0.12 * (1 - stamped);
    const scanning = p > T.scanStart && p < CUES.stamp ? 1 : 0;
    b.face.uGlitch.value = stamped > 0.01 ? 1.1 : 0.12 + scanning * 0.5 + lunge * 0.6;
    b.face.uFace.value = stamped > 0.3 ? 2 : t % 3.4 < 0.12 ? 1 : 0;
    b.bulb.scale.setScalar(Math.sin(t * 5) > 0 ? 1 : 0.55);
    U.uRedPos.value.set(0, 2.4, 1.6);
    w.rain.uniforms.uBot.value.set(0, 2.4, 1);
    w.scanGlow.position.z = 0.4;
    (w.scanGlow.material as unknown as { opacity: number }).opacity = 0.28 + 0.12 * Math.sin(t * 2) + stamped * 0.3;

    // kartu tes + sapuan (bab 3)
    const cv = ease(span(p, T.cardsIn)) * (1 - ease(span(p, T.cardsOut)));
    const c = w.cards;
    c.group.visible = cv > 0.001;
    c.scan.visible = c.group.visible;
    if (c.group.visible) {
      const spin = t * 0.45 + p * 5;
      c.cards.forEach((m, i) => {
        const a = spin + (i * Math.PI * 2) / 5;
        m.position.set(Math.sin(a) * 3.1, 2.3 + Math.sin(t * 1.4 + i) * 0.12, Math.cos(a) * 3.1);
        m.rotation.y = a;
        const lit = p > T.cardLit + i * T.cardGap;
        const tx = c.mats[i]!.map!;
        tx.offset.x = lit ? 0.5 : 0;
        m.scale.setScalar(Math.max(0.001, cv));
      });
      c.scan.position.set(0, 0.7 + ((t * 0.55) % 1) * 3.4, 0);
      c.scan.scale.setScalar(Math.max(0.001, cv));
    }

    // kenari + dompet (bab 4)
    const fu = ease(span(p, T.canaryFly));
    const sn = ease(span(p, T.snatch));
    const can = w.canary;
    can.group.visible = p > T.canaryFly[0] - 0.005 && p < 0.84;
    if (can.group.visible) {
      const P = can.group.position;
      if (sn <= 0) {
        const a = 1 - fu;
        P.set(a * a * P0.x + 2 * a * fu * P1.x + fu * fu * P2.x, a * a * P0.y + 2 * a * fu * P1.y + fu * fu * P2.y, a * a * P0.z + 2 * a * fu * P1.z + fu * fu * P2.z);
        can.group.rotation.set(-0.25 * (1 - fu), 2.1, 0);
      } else {
        P.set(lerp(P2.x, P3.x, sn), lerp(P2.y, P3.y, sn), lerp(P2.z, P3.z, sn));
        can.group.rotation.set(0.1, lerp(2.1, -1.2, ease(clamp01(sn * 2))), 0);
      }
      P.y += Math.sin(t * 6) * 0.05;
      const fl = Math.sin(t * 30) * 0.85;
      can.wingL.rotation.z = fl;
      can.wingR.rotation.z = -fl;
      can.wallet.visible = sn < 0.3;
      can.wallet.rotation.set(0, -1.75, Math.sin(t * 5) * 0.12);
    }
    const w2 = w.wallet2;
    const s3 = ease(span(p, [0.755, 0.8]));
    w2.visible = s3 > 0;
    if (w2.visible) {
      w2.position.set(lerp(0.2, WALLET_END.x, s3), lerp(2.0, WALLET_END.y, s3) + Math.sin(Math.PI * s3) * 1.4, lerp(1.1, WALLET_END.z, s3));
      w2.rotation.set(s3 * 1.2, s3 * 0.6, s3 * 7);
      w2.scale.set(1, lerp(1, 0.45, s3), 1);
    }
    const tc = clamp01(span(p, [0.62, 0.79]));
    const tr = w.trail;
    tr.visible = tc > 0.02;
    tr.geometry.setDrawRange(0, Math.floor(tc * tp.length));
    (tr.material as unknown as { opacity: number }).opacity = 1 - ease(span(p, [0.9, 0.96]));

    // stempel (bab 5)
    const sdrop = span(p, T.stampDrop);
    const lift = ease(span(p, T.stampLift));
    const st = w.stamp;
    st.group.visible = p > T.stampDrop[0] - 0.005 && lift < 1;
    if (st.group.visible) {
      const s = sdrop * sdrop;
      st.group.position.set(0, 2.32 + (1 - s) * 7 + lift * lift * 9, lerp(3.6, 1.34, s) + lift * 2);
      st.group.rotation.set(-(1 - s) * 0.7 + lift * 0.5, 0, 0);
    }
    st.mark.visible = p >= CUES.stamp;
    if (st.mark.visible) {
      const m = back(clamp01((p - CUES.stamp) / 0.02));
      st.mark.scale.setScalar(Math.max(0.01, lerp(1.7, 1, clamp01(m))));
      st.mark.rotation.z = -0.1;
    }

    // teks efek
    placeBoard(w.sfx.tok, p, 0.28, 0.37);
    w.sfx.tok.position.set(-2.1, 4.5, 3.8);
    placeBoard(w.sfx.hap, p, 0.745, 0.8);
    w.sfx.hap.position.set(0.9, 3.9, 1.7);
    placeBoard(w.sfx.kosong, p, 0.79, 0.87);
    w.sfx.kosong.position.set(-1.1, 1.7, 2.6);
    placeBoard(w.sfx.krak, p, CUES.stamp, 0.93);
    w.sfx.krak.position.set(1.7, 3.9, 1.4);

    // kamera
    poseAt(p, pose);
    const aspect = W / H;
    const k = aspect < 1 ? 1 + (1 / aspect - 1) * 0.55 : 1;
    lookAt.set(pose.look[0], pose.look[1], pose.look[2]);
    camera.position.set(
      lookAt.x + (pose.pos[0] - lookAt.x) * k,
      lookAt.y + (pose.pos[1] - lookAt.y) * k,
      lookAt.z + (pose.pos[2] - lookAt.z) * k,
    );
    camera.position.x = Math.max(-6.6, Math.min(6.6, camera.position.x));
    camera.position.y = Math.max(1.2, camera.position.y);
    if (shake > 0.002) camera.position.add(tmp.set(Math.sin(t * 61) * shake, Math.cos(t * 53) * shake, 0));
    camera.lookAt(lookAt);
    camera.fov = pose.fov;
    shiftAt(p, aspect < 1, shift);
    camera.setViewOffset(W, H, -shift.x * W, shift.y * H, W, H);
    world.sky.position.copy(camera.position);
    camera.updateMatrixWorld();
  };

  // ---- cue (suara + efek)
  const fire = (c: Cue): void => {
    sound.cue(c);
    if (c === 'stamp') {
      shake = 0.32;
      flash = 0.55;
    }
  };

  // ---- loop
  let ps = clamp01((window.scrollY - top) / total);
  let raf = 0;
  let last = 0;
  let frames = 0;
  let visible = false;
  const frame = (now: number): void => {
    raf = 0;
    if (!visible || document.hidden) return;
    const dt = Math.min(0.1, last ? (now - last) / 1000 : 0.016);
    last = now;
    const target = clamp01((window.scrollY - top) / total);
    const prev = ps;
    ps += (target - ps) * (1 - Math.exp(-dt * 7));
    if (Math.abs(target - ps) < 1e-4) ps = target;
    for (const c of cuesBetween(prev, ps)) fire(c);
    animate(ps, now / 1000, dt);
    fadePanels(W < H);
    if (usePost) post.render(renderer, world.scene, camera, now / 1000);
    else renderer.render(world.scene, camera);
    frames++;
    if (frames > 45 && quality.frame(dt)) applyQuality();
    raf = requestAnimationFrame(frame);
  };
  const run = (): void => {
    if (!raf && visible && !document.hidden) {
      last = 0;
      raf = requestAnimationFrame(frame);
    }
  };

  // ---- aktifkan mode imersif (rakit ulang tata letak, jaga posisi gulir)
  const anchor = root.getBoundingClientRect().top;
  document.documentElement.classList.add('imersif');
  const delta = root.getBoundingClientRect().top - anchor;
  if (Math.abs(delta) > 1 && root.getBoundingClientRect().top < 0) window.scrollBy(0, delta);
  measure();
  ps = clamp01((window.scrollY - top) / total);
  world.scene.traverse(() => undefined);
  await tick();
  if (renderer.extensions.has('KHR_parallel_shader_compile')) await renderer.compileAsync(world.scene, camera);
  else renderer.compile(world.scene, camera);
  // Render sekali saat semua objek masih terlihat supaya shader dan tekstur terunggah sebelum dipakai.
  poseAt(0, pose);
  camera.position.set(0, 4, 12);
  camera.lookAt(0, 2.4, 0);
  camera.updateMatrixWorld();
  post.render(renderer, world.scene, camera, 0);
  await tick();
  renderer.render(world.scene, camera);
  animate(ps, 0, 0.016);
  root.dataset.adegan = 'siap';

  new ResizeObserver(() => {
    measure();
  }).observe(stage);
  addEventListener('resize', measure);
  new IntersectionObserver(
    (e) => {
      visible = e[0]!.isIntersecting;
      run();
    },
    { threshold: 0 },
  ).observe(root);
  // Bagian cerita "berarti" terlihat kalau menyentuh pita tengah layar: pengatur suara baru muncul saat itu.
  let engaged = false;
  new IntersectionObserver(
    (e) => {
      engaged = e[0]!.isIntersecting;
      sound.setActive(engaged);
      if (toggle) toggle.hidden = !engaged;
      updateMasuk();
    },
    { rootMargin: '-30% 0px -30% 0px', threshold: 0 },
  ).observe(root);
  canvas.addEventListener('webglcontextlost', (ev) => {
    ev.preventDefault();
    visible = false;
    document.documentElement.classList.remove('imersif');
    if (masuk) masuk.hidden = true;
    if (toggle) toggle.hidden = true;
    sound.disable();
  });
  document.addEventListener('visibilitychange', run);

  // ---- tombol pilihan suara dan tombol di pojok
  const masuk = document.getElementById('masuk');
  const toggle = document.getElementById('suara') as HTMLButtonElement | null;
  const setToggle = (): void => {
    if (!toggle) return;
    toggle.setAttribute('aria-pressed', String(sound.on));
    toggle.setAttribute('aria-label', sound.on ? 'Matikan suara' : 'Nyalakan suara');
  };
  const enableSound = (): void => {
    void sound
      .enable()
      .catch(() => undefined)
      .then(setToggle);
  };
  let dismissed = false;
  const closeMasuk = (): void => {
    dismissed = true;
    if (masuk) masuk.hidden = true;
  };
  const formInView = (): boolean => {
    for (const f of document.querySelectorAll('.cek-form')) {
      const r = f.getBoundingClientRect();
      if (r.bottom > 0 && r.top < innerHeight) return true;
    }
    return false;
  };
  // Pilihan suara hanya tampil saat cerita benar-benar terlihat, tidak ada kolom yang sedang diisi, dan
  // kotak tempel link tidak sedang terlihat, jadi tidak pernah menutupi formulir.
  function updateMasuk(): void {
    if (!masuk || dismissed) return;
    const ae = document.activeElement;
    const typing = ae instanceof HTMLInputElement || ae instanceof HTMLTextAreaElement;
    masuk.hidden = !(engaged && !typing && !formInView());
  }
  masuk?.querySelectorAll<HTMLButtonElement>('[data-suara]').forEach((b) =>
    b.addEventListener('click', () => {
      if (b.dataset['suara'] === '1') enableSound();
      closeMasuk();
    }),
  );
  addEventListener('keydown', (ev) => {
    if (ev.key === 'Escape' && masuk && !masuk.hidden) closeMasuk();
  });
  addEventListener('scroll', updateMasuk, { passive: true });
  addEventListener('focusin', updateMasuk);
  addEventListener('focusout', () => setTimeout(updateMasuk, 0));
  toggle?.addEventListener('click', () => {
    if (sound.on) sound.disable();
    else enableSound();
    setToggle();
  });
  setToggle();
  run();
}
