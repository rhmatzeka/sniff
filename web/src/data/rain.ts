// Ubin hujan mulus (dibuat sekali): langit gelap = guratan kertas, tanah terang = guratan tinta.
let S = 7;
const rnd = (): number => { S = (S * 1664525 + 1013904223) >>> 0; return S / 4294967296; };
const T = (12 * Math.PI) / 180;
function ubin(n: number, len: number, lebar: number, warna: string, alpha: number): string {
  const TW = 136, TH = 640;
  let d = '';
  for (let i = 0; i < n; i++) {
    const l = len * (0.6 + rnd() * 0.8);
    const x = l * Math.sin(T) + 4 + rnd() * (TW - l * Math.sin(T) - 8);
    const y = 4 + rnd() * (TH - l - 8);
    d += `M${x.toFixed(0)} ${y.toFixed(0)}l${(-l * Math.sin(T)).toFixed(0)} ${(l * Math.cos(T)).toFixed(0)}`;
  }
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' width='${TW}' height='${TH}'><path d='${d}' stroke='${warna}' stroke-opacity='${alpha}' stroke-width='${lebar}' stroke-linecap='round' fill='none'/></svg>`;
  return `url("data:image/svg+xml,${encodeURIComponent(svg).replace(/'/g, '%27')}")`;
}
const terang = '#EFEDE8', tinta = '#141414';
function dua(n1: number, l1: number, w1: number, n2: number, l2: number, w2: number, warna: string, a1: number, a2: number): string {
  const TW = 136, TH = 640;
  let d1 = '', d2 = '';
  const buat = (n: number, len: number): string => {
    let d = '';
    for (let i = 0; i < n; i++) {
      const l = len * (0.6 + rnd() * 0.8);
      const x = l * Math.sin(T) + 4 + rnd() * (TW - l * Math.sin(T) - 8);
      const y = 4 + rnd() * (TH - l - 8);
      d += `M${x.toFixed(0)} ${y.toFixed(0)}l${(-l * Math.sin(T)).toFixed(0)} ${(l * Math.cos(T)).toFixed(0)}`;
    }
    return d;
  };
  d1 = buat(n1, l1); d2 = buat(n2, l2);
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' width='${TW}' height='${TH}'><path d='${d1}' stroke='${warna}' stroke-opacity='${a1}' stroke-width='${w1}' stroke-linecap='round' fill='none'/><path d='${d2}' stroke='${warna}' stroke-opacity='${a2}' stroke-width='${w2}' stroke-linecap='round' fill='none'/></svg>`;
  return `url("data:image/svg+xml,${encodeURIComponent(svg).replace(/'/g, '%27')}")`;
}
export const tiles = [dua(14, 26, 1.4, 9, 46, 2.2, terang, 0.55, 0.9), dua(14, 26, 1.4, 9, 46, 2.2, tinta, 0.45, 0.85)];
