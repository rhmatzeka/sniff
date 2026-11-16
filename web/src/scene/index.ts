// Pemuat adegan 3D: hanya progressive enhancement, dimuat setelah halaman tampil dan browser santai.
export function initScene(): void {
  const root = document.querySelector<HTMLElement>('.cerita');
  if (!root) return;
  const conn = (navigator as Navigator & { connection?: { saveData?: boolean; effectiveType?: string } }).connection;
  if (matchMedia('(prefers-reduced-motion: reduce)').matches || conn?.saveData || /(^|slow-)2g$/.test(conn?.effectiveType ?? '')) return;
  // Muat setelah halaman selesai dan browser santai, lalu tunggu tanda orang benar-benar memakai halaman
  // (gulir, sentuh, tombol) atau bagian cerita sudah dekat. Pengunjung yang diam tidak mengunduh apa-apa.
  let started = false;
  const load = (): void => {
    if (started) return;
    started = true;
    // Tanpa WebGL: jangan unduh three.js sama sekali.
    try {
      const c = document.createElement('canvas');
      const gl = c.getContext('webgl2') ?? c.getContext('webgl');
      if (!gl) return;
      gl.getExtension('WEBGL_lose_context')?.loseContext();
    } catch {
      return;
    }
    void import('./world')
      .then((m) => m.start(root))
      .catch(() => document.documentElement.classList.remove('imersif'));
  };
  const arm = (): void => {
    const opt = { once: true, passive: true } as const;
    for (const ev of ['scroll', 'pointerdown', 'keydown', 'touchstart'] as const) addEventListener(ev, load, opt);
    new IntersectionObserver((e) => e[0]?.isIntersecting && load(), { rootMargin: '0px 0px -35% 0px' }).observe(root);
  };
  const go = (): void => {
    const idle = window.requestIdleCallback ?? ((f: () => void) => setTimeout(f, 300));
    idle(arm, { timeout: 4000 });
  };
  if (document.readyState === 'complete') go();
  else addEventListener('load', go, { once: true });
}
initScene();
