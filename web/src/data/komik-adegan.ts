// Panel komik beranda setelah pembuka: ilustrasi AI yang dipaksa ke palet tinta flat (public/komik),
// digerakkan shader gerak.ts. Koordinat efek 0..1 dari kiri atas gambar.
import type { Gerak } from '../scripts/gerak';

const OCHRE: [number, number, number] = [0.11, 0.08, 0.25];

export const hp: Gerak = { gambar: '/komik/hp.webp', hp: '/komik/hp-kecil.webp', efek: [
  { tipe: 'hujan', kotak: [0, 0, 1, 1], kuat: 0.3, laju: 2.2 },
  { tipe: 'kelip', kotak: [0.63, 0.32, 0.78, 0.68], kuat: 0.05, laju: 6 },
  { tipe: 'kedip', kotak: [0.38, 0.2, 0.425, 0.25], laju: 3.8 },
] };
export const portal: Gerak = { gambar: '/komik/portal.webp', hp: '/komik/portal-kecil.webp', efek: [
  { tipe: 'kelip', kotak: [0.24, 0.06, 0.76, 0.82], kuat: 0.05, laju: 1.4 },
  { tipe: 'angin', kotak: [0.45, 0.34, 0.54, 0.84], kuat: 0.004, laju: 1.6, warna: OCHRE },
] };
export const kenari: Gerak = { gambar: '/komik/kenari.webp', hp: '/komik/kenari-kecil.webp', efek: [
  { tipe: 'ayun', kotak: [0.62, 0.3, 1, 0.86], kuat: 0.035, laju: 0.9, poros: [1.02, 0.42] },
  { tipe: 'ayun', kotak: [0.19, 0.54, 0.31, 0.69], kuat: 0.05, laju: 3.2, poros: [0.25, 0.7] },
] };
export const vonis: Gerak = { gambar: '/komik/vonis.webp', hp: '/komik/vonis-kecil.webp', efek: [
  { tipe: 'angin', kotak: [0.08, 0.3, 0.42, 0.95], kuat: 0.012, laju: 1.6 },
  { tipe: 'awan', kotak: [0.4, 0, 1, 0.85], kuat: 0.012, laju: 1 },
  { tipe: 'hujan', kotak: [0, 0, 1, 1], kuat: 0.3, laju: 2 },
] };
export const mata: Gerak = { gambar: '/komik/mata.webp', efek: [
  { tipe: 'kedip', kotak: [0.31, 0.43, 0.44, 0.61], laju: 3.2 },
  { tipe: 'hujan', kotak: [0.5, 0, 1, 1], kuat: 0.3, laju: 2.4 },
] };
