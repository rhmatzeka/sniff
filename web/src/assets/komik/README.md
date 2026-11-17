# Ilustrasi komik beranda

Delapan slot, nama berkas tetap (ekstensi boleh `webp`, `jpg`, `jpeg`, atau `png`):

| Nama | Rasio | Dipakai di |
|---|---|---|
| `p0-kabut` | 3:1 | pembuka, garis kabut (latar transparan, tanpa multiply) |
| `p1-kota` | 16:9 | bab 1, panel besar |
| `p1-inset-hp` | 4:3 | bab 1, inset |
| `p2-detektif` | 3:4 | bab 2, panel besar (sosok penuh) |
| `p2-inset-wajah` | 4:3 | bab 2, inset |
| `p3-interogasi` | 16:9 | bab 3 |
| `p4-kenari` | 4:3 | bab 4 |
| `p5-potret` | 3:4 | bab 5 |

## Mengganti dengan gambar asli

1. Simpan gambar dengan nama dan rasio di atas di folder ini (lebar minimal 1600 px).
   Berkas `webp` > `jpg` > `png` dipilih berurutan, jadi `p1-kota.webp` otomatis menang atas `p1-kota.png`.
2. `npm --prefix web run build`. Astro membuat AVIF dan WebP lebar 480/960/1600 (`<Picture>`), lalu
   `node web/scripts/budget.mjs` memeriksa ukuran (AVIF desktop <= 60 KB, 480 px <= 25 KB, cadangan WebP <= 130 KB).
   Kalau terlalu besar, turunkan `quality` di `src/components/Komik.astro`.
3. Latar putih polos ikut menyatu dengan kertas lewat `mix-blend-mode: multiply`.

## Ilustrasi bawaan

`svg/*.svg` adalah sumber gambar bawaan (digambar dengan kode di `web/scripts/ilustrasi/`):
`node web/scripts/ilustrasi/build.mjs` menulis ulang SVG, lalu `node web/scripts/raster.mjs`
membuat PNG 1600 px di folder ini. Hapus PNG bawaan kalau kamu memakai `webp`/`jpg` sendiri.
