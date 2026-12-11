// Panel komik beranda setelah pembuka: ilustrasi AI yang dipaksa ke palet tinta flat (public/comic),
// digerakkan shader motion.ts. Koordinat efek 0..1 dari kiri atas gambar.
import type { Gerak } from '../scripts/motion';


export const hp: Gerak = { gambar: '/comic/phone.webp', hp: '/comic/phone-small.webp', efek: [
  { tipe: 'hujan', kotak: [0, 0, 1, 1], kuat: 0.3, laju: 2.2 },
  { tipe: 'kelip', kotak: [0.63, 0.32, 0.78, 0.68], kuat: 0.05, laju: 6 },
  { tipe: 'kedip', kotak: [0.38, 0.2, 0.425, 0.25], laju: 3.8 },
] };
