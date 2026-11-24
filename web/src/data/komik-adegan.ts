// Panel komik beranda setelah pembuka: ilustrasi AI yang dipaksa ke palet tinta flat (public/komik),
// digerakkan shader gerak.ts. Koordinat efek 0..1 dari kiri atas gambar.
import type { Gerak } from '../scripts/gerak';

const OCHRE: [number, number, number] = [0.11, 0.08, 0.25];

export const hp: Gerak = { gambar: '/komik/hp.webp', hp: '/komik/hp-kecil.webp', efek: [
  { tipe: 'hujan', kotak: [0, 0, 1, 1], kuat: 0.3, laju: 2.2 },
  { tipe: 'kelip', kotak: [0.63, 0.32, 0.78, 0.68], kuat: 0.05, laju: 6 },
  { tipe: 'kedip', kotak: [0.38, 0.2, 0.425, 0.25], laju: 3.8 },
] };
export const potret: Gerak = { gambar: '/komik/potret.webp', efek: [
  { tipe: 'hujan', kotak: [0, 0, 1, 1], kuat: 0.35, laju: 2.4 },
  { tipe: 'kedip', kotak: [0.56, 0.29, 0.65, 0.345], laju: 4.6 },
  { tipe: 'angin', kotak: [0, 0.55, 1, 1], kuat: 0.004, laju: 1.2, warna: OCHRE },
] };
export const interogasi: Gerak = { gambar: '/komik/interogasi.webp', hp: '/komik/interogasi-kecil.webp', efek: [
  { tipe: 'ayun', kotak: [0.38, 0, 0.62, 0.17], kuat: 0.05, laju: 1.1, poros: [0.5, -0.06] },
  { tipe: 'kelip', kotak: [0.64, 0.3, 0.76, 0.5], kuat: 0.06, laju: 7 },
  { tipe: 'angin', kotak: [0.12, 0.35, 0.44, 1], kuat: 0.003, laju: 0.8, warna: OCHRE },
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
