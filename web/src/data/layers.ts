// Lapisan tiap ilustrasi: d = kedalaman gulir (persen tinggi, negatif = naik), x = faktor pointer,
// ax/per = ayun mendatar (px, detik), rot/rper = ayun putar (derajat, detik), fl/fper = kedip opasitas,
// pulse = denyut skala, org = titik putar, m = tampil di HP.
export interface Lapis { n: string; d: number; x?: number; ax?: number; per?: number; rot?: number; rper?: number; fl?: number; fper?: number; pulse?: number; pz?: number; lamp?: 1; rise?: number; org?: string; m?: 0; grab?: 1; inline?: 1; h?: 'sky' | 'bank' | 'glow' | 'drips'; w?: string; fc?: string; k?: 'bank' | 'ground' | 'fig' | 'clouds' }
export const lapis: Record<string, { w: number; h: number; l: Lapis[] }> = {
  // panel pembuka: langit gelap bergores, awan, tumpukan kabut yang tumbuh, tanah yang naik, detektif yang muncul dari kabut
  's1-detektif': { w: 1600, h: 900, l: [
    { n: 'sky', h: 'sky', d: 0 },
    { n: 'clouds', k: 'clouds', d: -1.2, x: 0.5, ax: 26, per: 36 },
    { n: 'bank', h: 'bank', k: 'bank', d: 0.2 },
    { n: 'ground', k: 'ground', d: 0 },
    { n: 'shadow', k: 'fig', w: 'sh', d: 1.0, x: 1.1 },
    { n: 'legL', k: 'fig', w: 'wl', d: 1.0, x: 1.1, org: '48.96% 60%' },
    { n: 'legR', k: 'fig', w: 'wr', d: 1.0, x: 1.1, org: '52.06% 60%' },
    { n: 'tail', k: 'fig', w: 'tail', d: 1.0, x: 1.1, org: '54.85% 48.98%' },
    { n: 'body', k: 'fig', w: 'body', d: 1.0, x: 1.1 },
    { n: 'arm', k: 'fig', w: 'arm', d: 1.0, x: 1.1, org: '49.74% 32.17%' },
    { n: 'head', k: 'fig', w: 'head', d: 1.0, x: 1.1 },
    { n: 'fx', d: 1.9, x: 1.8, fl: 0.12, fper: 1.7, m: 0, pz: 0.26 },
  ] },
  'p6-portret': { w: 900, h: 1200, l: [
    { n: 'fig', w: 'fh', fc: '53.3% 41.7%', d: 0.8, x: 1.1 },
    { n: 'eye', w: 'fe', fc: '53.3% 41.7%', org: '50.2% 41.7%', d: 0.8, x: 1.1 },
    { n: 'hat', w: 'fa', fc: '53.3% 41.7%', org: '50% 33%', d: 0.8, x: 1.1 },
  ] },
  'p1-kota': { w: 1600, h: 900, l: [
    { n: 'bg', d: 0 },
    { n: 'clouds', d: -1.6, x: 0.5, ax: 36, per: 40 },
    { n: 'fig', d: 0.9, x: 1.1 },
    { n: 'fx', d: 1.8, x: 1.7, fl: 0.18, fper: 1.3, m: 0 },
  ] },
  'p1-inset-hp': { w: 1200, h: 900, l: [
    { n: 'bg', d: 0 },
    { n: 'glow', h: 'glow', d: 0 },
    { n: 'fx', d: 0.2, x: 0.4, fl: 0.4, fper: 2.2 },
    { n: 'fig', d: 0.7, x: 1.2, pulse: 0.012, per: 3.2 },
    { n: 'msg', w: 'msg', org: '39.5% 68.8%', d: 0.7, x: 1.2 },
    { n: 'thumb', w: 'thumb', d: 0.7, x: 1.2 },
  ] },
  'p2-detektif': { w: 1600, h: 900, l: [
    { n: 'bg', d: 0 },
    { n: 'clouds', d: -1.2, x: 0.5, ax: 26, per: 36 },
    { n: 'fig', d: 1.0, x: 1.1, rot: 0.6, rper: 5, org: '50% 96%', pz: 0.16 },
    { n: 'fx', d: 1.9, x: 1.8, fl: 0.12, fper: 1.7, m: 0, pz: 0.26 },
  ] },
  'p2-inset-wajah': { w: 1200, h: 900, l: [
    { n: 'bg', d: 0 },
    { n: 'fig', w: 'fh', fc: '44.4% 47.4%', d: 0.6, x: 1.1 },
    { n: 'eye', w: 'fe', fc: '44.4% 47.4%', org: '36.7% 47.4%', d: 0.6, x: 1.1 },
    { n: 'hat', w: 'fa', fc: '44.4% 47.4%', org: '50% 22%', d: 0.6, x: 1.1 },
    { n: 'drips', h: 'drips', d: 0.6 },
  ] },
  'p3-interogasi': { w: 1600, h: 900, l: [
    { n: 'bg', d: 0 },
    { n: 'clouds', d: -0.3, x: 0.3, fl: 0.07, fper: 0.8, lamp: 1, org: '50% 10%' },
    { n: 'fig', d: 0.7, x: 1.1, rise: 22 },
    { n: 'rob', d: 1.3, x: 1.5, rise: 34 },
    { n: 'rface', w: 'rf', org: '81.25% 47.8%', d: 1.3, x: 1.5 },
    { n: 'fx', d: 2.1, x: 2.1, fl: 0.2, fper: 1.5, m: 0 },
  ] },
  'p4-kenari': { w: 1600, h: 900, l: [
    { n: 'bg', d: 0 },
    { n: 'clouds', d: -1.2, x: 0.5, ax: 30, per: 38 },
    { n: 'fig', d: 0.8, x: 1.1, ax: 6, per: 3, pz: 0.14 },
    { n: 'wing', d: 0.8, x: 1.1, ax: 6, per: 3, rot: 9, rper: 0.55, org: '33% 48%' },
    { n: 'claw', w: 'claw', d: 1.5, x: 1.6, ax: 10, per: 3.4, grab: 1, pz: 0.18 },
  ] },
  'p5-inset-mata': { w: 1200, h: 400, l: [{ n: 'bg', d: 0 }, { n: 'fig', d: 0.5, x: 1.2 }] },
  'p5-potret': { w: 900, h: 1200, l: [
    { n: 'bg', d: 0 },
    { n: 'fig', d: 1.0, x: 1.1, rot: 0.3, rper: 6, org: '50% 100%' },
    { n: 'fx', d: 1.8, x: 1.8, fl: 0.2, fper: 1.4, m: 0 },
  ] },
};
