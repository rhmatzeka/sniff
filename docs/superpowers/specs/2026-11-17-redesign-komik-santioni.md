# Redesign beranda: komik tinta gaya Santioni (2026-11-17)

User menilai beranda 3D "Detektif Malam" jelek dan tidak mirip referensi. Referensi yang ditunjuk user (screenshot santionispirits.com):

1. **Pembuka**: latar gelap arang (#222) dengan sapuan kuas abu, judul serif besar putih di tengah ("THE NOTTURNO EXPERIENCE"), gumpalan kabut/awan putih di bawah.
2. **Panel komik**: kertas putih tulang, ilustrasi tinta hitam-putih dengan arsiran (cross-hatching), SATU warna aksen cokelat ochre di pakaian tokoh, panel-panel ditata kolase (satu panel besar + panel kecil close-up yang menumpuk di tepi), garis kecepatan tipis, kotak narasi persegi putih dengan garis hitam dan teks kapital kecil, kata kunci merah tua.
3. **Potret**: tokoh profil besar keluar dari bingkai panel, dua kotak narasi di kiri-atas dan kanan-bawah.
4. Navigasi kanan-atas: kotak putih bergaris hitam ("EXPERIENCE | COLLECTION"), tombol suara kecil kanan-bawah.

## Keputusan

- **Adegan three.js dihapus.** Beranda jadi komik 2D dengan parallax dan reveal saat scroll (CSS scroll-driven animation bila didukung, cadangan IntersectionObserver). Lebih ringan dan lebih mirip referensi. Suara prosedural (Web Audio) dipertahankan, tombol kanan-bawah.
- **Aset**: ilustrasi dibuat user dengan generator gambar AI dari prompt Claude, lalu dioptimasi jadi WebP/AVIF (≤ 120 KB per panel di desktop, versi HP lebih kecil, `srcset`, `loading="lazy"` kecuali pembuka). Latar gambar putih polos → ditempel dengan `mix-blend-mode: multiply` di atas kertas.
- Sampai gambar datang: placeholder SVG sederhana bergaya tinta dengan ukuran/rasio final.
- **Palet**: kertas #EFEDE8 (tekstur noise halus), tinta #141414, ochre #A68A5B, merah #9E1B1B, arang pembuka #1F1F1F.
- **Tipografi**: judul serif display tinggi (satu woff2 self-hosted ≤ 40 KB, mis. "Cinzel Decorative"/"Bodoni Moda" subset — pilih yang lisensinya OFL), teks narasi sans kapital kecil (font sistem tebal), Bangers dihapus.
- **Hero di tengah**: judul, kalimat, kotak tempel link + tombol CEK semuanya rata tengah, lebar maksimum ±720 px.
- **Bug**: halaman punya scroll horizontal — wajib nol overflow di 320–1920 px.
- **FAQ**: gaya kotak narasi komik (bingkai tinta, pertanyaan kapital kecil, ikon +/− tinta), bukan daftar kotak polos.
- **Halaman rapor** ikut palet/tipografi baru (kertas, tinta, stempel merah) supaya satu dunia, tetap tanpa JS berat.
- Anggaran tetap: halaman awal ≤ 50 KB gzip di luar gambar; Lighthouse mobile ≥ 95 performa, SEO 100; LCP < 2 s dengan gambar pembuka.

## Alur cerita panel (urutan scroll)

0. Pembuka gelap: "THE CEK AGENT EXPERIENCE" + kabut → kotak tempel link di tengah di bawahnya.
1. Kota malam berhujan, HP menyala dengan pesan bot ("Halo kak! Bot trading AI, dijamin untung 10%/hari"). Inset: tangan memegang HP.
2. Detektif bermantel ochre + fedora berjalan di kabut (panel besar), inset close-up wajah di bawah topi. Narasi: "Saya pura-pura jadi user biasa."
3. Interogasi: detektif duduk berhadapan dengan robot berwajah layar tersenyum di bawah lampu gantung; lima kartu T1–T5.
4. Umpan kenari: burung kenari membawa dompet kecil terbang ke tangan robot yang menyambar.
5. Vonis: potret profil detektif besar; stempel merah BAHAYA (CSS/SVG, bukan gambar) menghantam; kotak tempel link lagi.
