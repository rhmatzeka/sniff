# Ilustrasi komik beranda (berlapis)

Tiap panel dibangun dari beberapa lapisan transparan yang bergerak beda kecepatan (parallax gulir, pointer,
dan gerak ambient). Nama berkas: `<panel>-<lapisan>.png` (atau `.webp`/`.jpg`), semua lapisan satu panel
berukuran sama (rasio di bawah). Daftar lapisan dan parameter gerak ada di `src/data/layers.ts`.

| Panel | Rasio | Lapisan (belakang ke depan) |
|---|---|---|
| `p0-fog` | 3:1 | satu lapis (hanyut pelan lewat CSS) |
| `p1-city` | 16:9 | bg, clouds, fig, fx |
| `p1-inset-phone` | 4:3 | bg, fx, fig |
| `p2-detective` | 3:4 | bg, clouds, fig, fx |
| `p2-inset-face` | 4:3 | bg, fig |
| `p3-interrogation` | 16:9 | bg, clouds (cahaya lampu), fig (detektif), rob (robot + meja), fx |
| `p4-canary` | 4:3 | bg, clouds, fig, wing, claw, fx |
| `p5-portrait` | 3:4 | bg, fig, fx |

`bg` buram penuh; lapisan lain transparan. Lapisan `fx` (garis kecepatan, hujan) disembunyikan di HP.

## Membangun ulang atau mengganti

- Gambar bawaan digambar dengan kode: `node web/scripts/illustrations/build.mjs` menulis `svg/*.svg`
  (penanda `<!--L:nama-->` di `scenes.mjs` memisahkan lapisan), lalu `node web/scripts/raster.mjs`
  membuat PNG 1600 px di folder ini.
- Untuk ilustrasi asli: taruh berkas dengan nama lapisan yang sama (webp > jpg > png dipilih berurutan,
  lebar minimal 1600 px, rasio sama), lalu `npm --prefix web run build`. Astro membuat AVIF dan WebP
  480/960/1600; `node web/scripts/budget.mjs` memeriksa ukuran (AVIF desktop <= 60 KB, 480 px <= 25 KB,
  cadangan WebP <= 130 KB). Turunkan `quality` di `src/components/Panel.astro` bila terlalu besar.
