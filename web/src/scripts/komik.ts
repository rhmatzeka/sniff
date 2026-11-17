// Adegan komik: tiap bab menempel (sticky) selama 250svh; elemen .pop muncul satu per satu saat
// progres gulir melewati ambang data-t. Di layar sempit tiap elemen muncul saat masuk layar.
const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
const adegan = [...document.querySelectorAll<HTMLElement>('.adegan')];
const pops = [...document.querySelectorAll<HTMLElement>('.pop')];
const lebar = matchMedia('(min-width: 900px)');
let raf = 0;

function stempel(el: HTMLElement, on: boolean): void {
  if (el.classList.contains('stempel-k') && on && !el.classList.contains('on')) dispatchEvent(new CustomEvent('cek:stempel'));
}

function hitung(): void {
  raf = 0;
  const vh = innerHeight;
  if (lebar.matches) {
    for (const s of adegan) {
      const r = s.getBoundingClientRect();
      if (r.bottom < -vh || r.top > vh * 2) continue;
      const p = -r.top / Math.max(1, r.height - vh);
      for (const el of s.querySelectorAll<HTMLElement>('.pop')) {
        const on = p >= Number(el.dataset['t']);
        stempel(el, on);
        el.classList.toggle('on', on);
      }
    }
  } else {
    for (const el of pops) {
      const y = el.getBoundingClientRect().top;
      if (y < vh * 0.86) {
        stempel(el, true);
        el.classList.add('on');
      } else if (y > vh) el.classList.remove('on');
    }
  }
}
const minta = (): void => {
  if (!raf) raf = requestAnimationFrame(hitung);
};
if (reduce) for (const el of pops) el.classList.add('on');
else {
  document.documentElement.classList.add('gerak');
  addEventListener('scroll', minta, { passive: true });
  addEventListener('resize', minta);
  hitung();
}
