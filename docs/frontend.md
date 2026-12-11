# Frontend (`web/`)

Situs Astro statis. Beranda adalah komik tinta yang digulir (gaya referensi santionispirits.com). Halaman lain sederhana dan ringan.

## Struktur beranda

Urutan di `src/pages/index.astro`:

| Bagian | Komponen | Isi |
|---|---|---|
| Pembuka | `Opening.astro` | Layar judul + form cek; saat digulir layar penuh menyusut jadi panel berbingkai, awan naik, detektif berjalan muncul |
| Bab 1 | `PanelPortrait.astro` | Potret detektif menyamar |
| Bab 2 | `PanelStairs.astro` | Tangga menuju monolit bermata merah, balon chat bergiliran |
| Bab 3 | `PanelPortal.astro` | Portal monolit, adegan bergeser pelan mengikuti gulir |
| Bab 4 | `PanelEnter.astro` | Empat panel aula merapat ke lingkaran merah |
| Bab 5 | `PanelVerdict.astro` | Tinta naik, aula merah, mata detektif, tiga lampu vonis |
| Akhir | `Outro.astro` | Manifesto, poster dengan kaca pembesar, cap vonis, form cek, FAQ, footer |

Sebelum beranda terbuka, layar muat 0-100 (`scripts/loader.ts`) menunggu semua gambar, video, dan gambar efek selesai dimuat dan di-decode, supaya tidak ada panel kosong saat digulir cepat.

## Skrip animasi

| Skrip | Fungsi |
|---|---|
| `comic-ink.ts` | Mesin gulir: animasi pembuka, panel, tangga, parallax pointer, komponen kecil yang masuk sekali, Lenis untuk roda mouse, jeda animasi bagian di luar layar |
| `scroll-y.ts` | Posisi gulir bersama (lihat aturan performa) |
| `scroll-active.ts` | Layar sentuh: efek latar diam selama jari menggulir |
| `cloud-gl.ts` | Awan bergolak pembuka (WebGL2 metaball, dua tahap) |
| `hall-gl.ts` | Aula Bab 5 dengan tinta mendidih (WebGL2) |
| `ink-rise.ts` | Peralihan tinta garis naik di Bab 5 dan bagian akhir (WebGL2) |
| `sky-brush.ts`, `wind-canvas.ts` | Langit sapuan kuas dan angin/debu (Canvas 2D) |
| `ink-frame.ts` | Garis bingkai panel besar yang menggumpal di dekat mouse |
| `motion.ts` | Inset bergerak (kain, kabut, hujan) dari satu gambar (WebGL) |
| `scroll-ink.ts` | Penanda gulir tinta pengganti scrollbar + logo yang berganti warna per piksel |
| `outro.ts` | Kaca pembesar dan cap vonis di bagian akhir |
| `music.ts`, `sound.ts` | Musik per bab dan efek suara (mati sampai pengguna menyalakan) |

Animasi yang mengikuti gulir memakai CSS scroll-driven animation (`animation-timeline: view()`) kalau browser mendukung (kelas `.stl` di `<html>`), dengan cadangan JS.

## Aturan performa

Aturan ini lahir dari pengukuran. Melanggarnya pernah membuat beranda patah-patah.

1. Jangan membaca layout di dalam `requestAnimationFrame` sesudah ada style yang ditulis. `window.scrollY`, `offsetHeight`, `getBoundingClientRect`, `getComputedStyle`, dan `elementsFromPoint` memaksa browser menghitung ulang gaya dan layout di tengah frame. Pakai `gulirY()` dari `scroll-y.ts` dan cache geometri per `geoVersi` (diukur ulang hanya saat ukuran halaman berubah).
2. Animasi gulir digambar di callback `lenis.on('scroll')`, di frame yang sama dengan langkah Lenis. Lewat event scroll window, transform menyusul satu frame terlambat dan adegan terlihat bergetar.
3. Pembacaan warna latar untuk logo dan penanda gulir (`scroll-ink.ts`) dilakukan lewat `setTimeout`, paling sering tiap 140 ms, bukan tiap frame.
4. Animasi CSS berbasis waktu di bagian luar layar dijeda lewat Web Animations API (`getAnimations`, hanya `CSSAnimation` di `document.timeline`). Jangan pakai aturan `.luar-layar *{animation-play-state:paused}`: aturan itu menghitung ulang gaya seluruh isi bab tiap ganti bab dan ikut membekukan animasi gulir, sehingga panel Bab 4 melompat.
5. Animasi yang digerakkan gulir (timeline bukan `document.timeline`) tidak boleh pernah dijeda.
6. Ukuran elemen jangan diubah tiap frame. Bingkai pembuka berukuran akhir tetap dan hanya di-`translate`/`scale`; dulu `inset` yang berubah memicu ResizeObserver dan membangun ulang SVG tiap frame.
7. Kanvas animasi adalah beban terbesar di HP. Di layar sentuh: aula 10 fps dan maks ~0,55 juta piksel, langit 15 fps, angin 20 fps, tinta naik maks 1x piksel. Selama jari menggulir, efek yang bergerak sendiri tidak digambar ulang (`scroll-active.ts`).
8. Shader jangan menghitung tiap piksel terhadap semua objek. Awan pembuka memakai dua tahap: tiap lingkaran digambar instanced seluas jangkauannya ke tekstur medan R16F, lalu satu lintasan ambang. Jalur lama tetap ada sebagai cadangan (`?awan=lama`, atau otomatis tanpa `EXT_color_buffer_float`).
9. Gambar adegan memakai `decoding="sync"`. Dengan async, Chrome boleh menampilkan petak tanpa gambar lalu menyusulkannya saat digulir cepat.
10. Kalau digulir cepat (lebih dari 1800 px/detik), komponen kecil langsung tampil tanpa fade. Digulir pelan, animasi masuknya tetap.
11. Jangan pakai `content-visibility` untuk bab: bab yang bangun harus digambar ulang dan sempat kosong.
12. Elemen dengan animasi gulir jangan diberi parallax mouse (`data-dalam`). Gabungan keduanya patah-patah.
13. Jangan memakai SVG beranimasi besar (repaint tiap frame); pakai kanvas.

## Mengukur

Selalu ukur sebelum dan sesudah mengubah animasi. Build lalu jalankan `npx astro preview`. Script QA di `web/scripts/` memakai `playwright-core` (`npm i -D playwright-core`, atau arahkan `PLAYWRIGHT_CORE` ke salinan yang sudah ada).

```
node scripts/scroll-perf.mjs                     # desktop 1808x930, GPU asli (Vulkan), gulir roda
HP=1 node scripts/scroll-perf.mjs                 # emulasi HP 390x844 DPR 3, CPU 4x, gulir sentuh
TRACE=trace.json node scripts/scroll-perf.mjs     # rekam trace Chrome untuk dibedah
```

Laporan per bab: p50/p95 waktu frame dan `j25` (jumlah frame di atas 25 ms). Patokan desktop: 0-4 frame di atas 25 ms dari sekitar 1.000.

Dua hal yang pernah menyesatkan:

- Emulasi HP dengan GPU laptop menyembunyikan masalah GPU HP. Untuk meniru GPU lemah, jalankan Chromium tanpa flag Vulkan (SwiftShader) dan hitung frame compositor yang dibuang (`PipelineReporter`, state `STATE_DROPPED`) dari trace, bukan ritme `requestAnimationFrame`.
- Angka dengan GPU software sangat terpengaruh beban laptop. Bandingkan versi lama dan baru berselang-seling di waktu yang sama, dan ulangi kondisi dasar untuk melihat variasinya.

Ukuran paling akurat untuk HP tetap diambil dari HP asli lewat Chrome remote debugging (`adb`, `chrome://inspect`).

## Bahasa Inggris

`npm run build` menjalankan `astro build` lalu `scripts/translate.mjs`, yang menulis `dist/en/*` dari kamus `src/i18n/en.json`. Teks Indonesia yang belum ada di kamus membuat build gagal; `node scripts/translate.mjs --kurang` mencetak daftar yang belum diterjemahkan. Rapor versi Inggris diterjemahkan server (`server/src/i18n.rs`).

## SEO

- `<title>`, deskripsi, kanonik, Open Graph, dan Twitter card diatur di `src/layouts/Base.astro`.
- `hreflang` id/en/x-default dan `og:locale:alternate` ada di halaman yang punya versi Inggris (`/`, `/daftar`, `/akurasi`, `/ekstensi`) dan di halaman rapor.
- JSON-LD: beranda punya `WebSite`, `Organization` (logo `icon-512.png`), `WebApplication` dengan harga, dan `FAQPage`; `/daftar` punya `BreadcrumbList` dan `Service`; `/akurasi` dan `/ekstensi` punya `BreadcrumbList`.
- Ikon situs (`favicon.ico`, `favicon.svg`, `apple-touch-icon.png`, `icon-192.png`, `icon-512.png`, `site.webmanifest`) dibuat dari logo dengan `node scripts/icons.mjs`.
- Sitemap dibuat server (`/sitemap.xml`), termasuk versi Inggris tiap halaman dan rapor.

Layar muat 0-100 membuat Largest Contentful Paint beranda lambat. Itu pilihan desain yang disengaja (tidak ada aset kosong saat digulir).

## Penjaga desain

`src/scripts/design-guard.ts` mematikan klik kanan dan seret pada aset. Di server, `design_guard.rs` menolak crawler AI dan alat otomatis di beranda dan aset desain (`/comic`, `/_astro`, `/fonts`, `/music`), dan aset itu hanya diberikan kalau dimuat oleh halaman Sniff sendiri. Alat uji headless harus mengirim `x-cek-pratinjau: <ADMIN_KEY>` saat menguji situs live.
