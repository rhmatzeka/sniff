// Isi adegan beranda: ilustrasi AI (public/adegan) + efek gerak shader. Koordinat efek 0..1 dari kiri atas gambar.
import type { Gerak } from '../scripts/gerak';

interface Konf {
  bab: number; judul: string; alt: string; gerak: Gerak; ar: number;
  tinggi?: number; latar?: 'kertas' | 'gelap' | 'merah';
  ox?: string; oy?: string; mox?: string; moy?: string; fokus?: string; awal?: number; zoom?: number;
}

const OCHRE: [number, number, number] = [0.11, 0.06, 0.3];

export const adegan: Record<'hp' | 'detektif' | 'interogasi' | 'kenari' | 'vonis', Konf> & { wajah: Gerak; mata: Gerak } = {
  hp: {
    bab: 1, judul: 'Bab 1: bot muncul di chat', ar: 1.725, latar: 'gelap', tinggi: 280,
    alt: 'Detektif menatap layar HP yang menyala berisi pesan bot di depan dinding merah',
    ox: '50%', oy: '50%', mox: '70%', fokus: '68% 48%', awal: 0.62, zoom: 0.24,
    gerak: { gambar: '/adegan/s2.webp', hp: '/adegan/s2-hp.webp', efek: [
      { tipe: 'hujan', kotak: [0, 0, 1, 1], kuat: 0.35, laju: 2.2 },
      { tipe: 'kelip', kotak: [0.63, 0.32, 0.78, 0.68], kuat: 0.05, laju: 6 },
      { tipe: 'kedip', kotak: [0.38, 0.2, 0.425, 0.25], laju: 3.8 },
    ] },
  },
  detektif: {
    bab: 2, judul: 'Bab 2: detektif menyamar', ar: 1.75, tinggi: 340,
    alt: 'Detektif bermantel coklat dan topi fedora berdiri di bukit berkabut, mantelnya berkibar ditiup angin',
    ox: '30%', oy: '40%', mox: '26%', fokus: '30% 12%', awal: 0.58, zoom: 0.22,
    gerak: { gambar: '/adegan/s1.webp', hp: '/adegan/s1-hp.webp', efek: [
      { tipe: 'angin', kotak: [0.08, 0.3, 0.42, 0.95], kuat: 0.012, laju: 1.6, warna: OCHRE },
      { tipe: 'angin', kotak: [0, 0.8, 1, 1], kuat: 0.006, laju: 1.2 },
      { tipe: 'awan', kotak: [0.4, 0, 1, 0.85], kuat: 0.012, laju: 1 },
      { tipe: 'awan', kotak: [0, 0, 0.22, 0.55], kuat: 0.01, laju: 0.8 },
    ] },
  },
  interogasi: {
    bab: 3, judul: 'Bab 3: interogasi lima tes', ar: 1.8, latar: 'gelap', tinggi: 300,
    alt: 'Detektif duduk berhadapan dengan robot berkepala TV yang tersenyum di bawah lampu gantung',
    ox: '50%', oy: '40%', mox: '74%', fokus: '60% 40%', awal: 0.6, zoom: 0.16,
    gerak: { gambar: '/adegan/s3.webp', hp: '/adegan/s3-hp.webp', efek: [
      { tipe: 'ayun', kotak: [0.38, 0, 0.62, 0.17], kuat: 0.05, laju: 1.1, poros: [0.5, -0.06] },
      { tipe: 'kelip', kotak: [0.64, 0.3, 0.76, 0.5], kuat: 0.06, laju: 7 },
      { tipe: 'angin', kotak: [0.12, 0.35, 0.44, 1], kuat: 0.003, laju: 0.8, warna: OCHRE },
      { tipe: 'awan', kotak: [0.45, 0.05, 0.98, 0.85], kuat: 0.004, laju: 0.6 },
    ] },
  },
  kenari: {
    bab: 4, judul: 'Bab 4: umpan kenari', ar: 1.765, latar: 'merah', tinggi: 300,
    alt: 'Tangan robot logam merayap ke dompet kulit yang dijaga burung kenari kuning',
    ox: '50%', oy: '50%', mox: '30%', fokus: '40% 70%', awal: 0.6, zoom: 0.18,
    gerak: { gambar: '/adegan/s4.webp', hp: '/adegan/s4-hp.webp', efek: [
      { tipe: 'ayun', kotak: [0.62, 0.3, 1, 0.86], kuat: 0.035, laju: 0.9, poros: [1.02, 0.42] },
      { tipe: 'ayun', kotak: [0.19, 0.54, 0.31, 0.69], kuat: 0.05, laju: 3.2, poros: [0.25, 0.7] },
      { tipe: 'angin', kotak: [0.35, 0.25, 0.8, 0.85], kuat: 0.002, laju: 0.6, warna: OCHRE },
    ] },
  },
  vonis: {
    bab: 5, judul: 'Bab 5: vonis keluar', ar: 1.75, latar: 'merah', tinggi: 320,
    alt: 'Siluet hitam detektif bermantel di bukit, langit dan kabut merah darah',
    ox: '50%', oy: '50%', mox: '26%', fokus: '30% 20%', awal: 0.6, zoom: 0.14,
    gerak: { gambar: '/adegan/s6.webp', hp: '/adegan/s6-hp.webp', efek: [
      { tipe: 'angin', kotak: [0.08, 0.3, 0.42, 0.95], kuat: 0.012, laju: 1.6 },
      { tipe: 'awan', kotak: [0.4, 0, 1, 0.85], kuat: 0.012, laju: 1 },
      { tipe: 'awan', kotak: [0, 0, 0.22, 0.55], kuat: 0.01, laju: 0.8 },
      { tipe: 'hujan', kotak: [0, 0, 1, 1], kuat: 0.3, laju: 2 },
    ] },
  },
  wajah: { gambar: '/adegan/s1b.webp', efek: [
    { tipe: 'hujan', kotak: [0, 0, 1, 1], kuat: 0.4, laju: 2.4 },
    { tipe: 'kedip', kotak: [0.505, 0.31, 0.6, 0.375], laju: 4.5 },
  ] },
  mata: { gambar: '/adegan/s5.webp', efek: [
    { tipe: 'kedip', kotak: [0.31, 0.43, 0.44, 0.61], laju: 3.2 },
    { tipe: 'hujan', kotak: [0.5, 0, 1, 1], kuat: 0.3, laju: 2.4 },
  ] },
};

/** layar HP di gambar s2 (koordinat % gambar; layar condong, lihat .layar di index) */
export const layarHp = '--x:69.8%;--y:34%;--w:7.4%;--h:32%';
