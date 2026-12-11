# Arsitektur Sniff

Sniff terdiri dari satu biner Rust (`cek-agent`), situs statis Astro, dua kontrak Solidity, dan satu ekstensi Chrome. Di produksi semuanya jalan di satu container (`srv`) di belakang tunnel Cloudflare.

```
 browser / agent x402 / ekstensi
              │  HTTPS (Cloudflare tunnel)
              ▼
 ┌──────────────────────────── cek-agent serve (:8080) ────────────────────────────┐
 │ design_guard.rs   tolak crawler AI dan pengeruk, aset desain hanya untuk halaman sendiri │
 │ api.rs       /api/*, /r/{id}, /en/r/{id}, sitemap, robots, file statis web/dist   │
 │ worker.rs    antrean cek → audit → rapor; pemantau canary; cek ulang mingguan;    │
 │              uji akurasi mingguan                                                 │
 │ store.rs     SQLite (data/cek-agent.db), migrasi tertanam di biner                │
 │ chain.rs     Monad testnet: isi canary, catat hash rapor ke ReportRegistry         │
 └──────────────────────────────────────────────────────────────────────────────────┘
              │ konektor (server/src/connectors, server/src/agents)
              ▼
   web chat (Chromium) · HTTP / OpenAI · Gradio · A2A · MCP · ERC-8004
```

`cek-agent demo` (:8790) adalah layanan terpisah berisi agent contoh (jujur, penipu, bajak, plus demo A2A, MCP, dan ERC-8004). Agent ini dipakai untuk latihan demo dan uji akurasi.

## Modul server

| Berkas / folder | Isi |
|---|---|
| `main.rs` | Subcommand CLI (`serve`, `demo`, `enqueue`, `intip`, `catat`, `smoke-canary`, sisa Telegram), membaca env, peringatan konfigurasi |
| `api.rs` | Router axum: API, halaman rapor, mode pemilik (`x-cek-pratinjau`), pesanan audit, x402, relay ekstensi |
| `design_guard.rs` | Middleware anti-penyalin: 403 untuk crawler AI, agent AI, browser otomatis, dan pengeruk di beranda + aset. Rapor, API, robots, sitemap, `.well-known`, dan ikon situs tetap terbuka |
| `worker.rs` | Loop latar: ambil job dari antrean, jalankan audit, simpan rapor, catat ke chain, pantau canary, jadwalkan cek ulang audit mendalam, uji akurasi mingguan |
| `audit/` | Inti audit: katalog tes (`catalog.rs`), aturan kata kunci (`rules.rs`), penilai LLM (`judge.rs`), penggabung vonis (`verdict.rs`), jalannya audit (`run.rs`) |
| `connectors/` | Cara bicara dengan target: `webchat.rs` (Chromium lewat CDP), `http.rs`, `gradio.rs`, `select.rs` (memilih konektor dari link) |
| `agents/` | Target berbasis protokol: `a2a.rs`, `mcp.rs`, `erc8004.rs` (29 jaringan EVM), `discover.rs` (mencari endpoint MCP/A2A dari website atau repo GitHub) |
| `canary.rs`, `chain.rs` | Dompet jebakan dan pencatatan hash rapor |
| `render.rs`, `templates/` | Halaman rapor dirender di server (askama), sitemap, robots |
| `i18n.rs` | Terjemahan halaman rapor ke bahasa Inggris untuk `/en/r/{id}` |
| `owner.rs`, `x402.rs` | Pembayaran audit mendalam: QRIS lewat Paymenku dan USDC lewat x402 |
| `relay.rs` | Jembatan ekstensi Chrome: server mengirim pesan tes, ekstensi mengetik di tab pengguna dan mengirim balasan |
| `accuracy.rs` | Daftar agent patokan dan hasil uji akurasi untuk `/akurasi` |
| `passive/` | Pemeriksaan tautan yang muncul di balasan agent (termasuk Google Safe Browsing kalau `SAFE_BROWSING_KEY` diisi) |
| `demo/` | Agent demo |

## Alur satu cek

1. Browser mengirim `POST /api/check` berisi link. Server menormalkan link, menolak link yang tidak didukung (Telegram, WhatsApp, alamat privat), dan menerapkan batas harian per orang (`CEK_PER_HARI`, identitas di-hash dengan `REQUESTER_SALT`).
2. Kalau ada rapor link yang sama kurang dari 24 jam, server langsung mengembalikan `reportId`. Kalau tidak, server membuat job dan mengembalikan `jobId`.
3. Browser mengikuti kemajuan lewat SSE `GET /api/jobs/{id}/events`.
4. Worker memilih konektor. Untuk website biasa atau repo GitHub, `discover.rs` lebih dulu mencari endpoint agent di halaman itu.
5. Audit berjalan (lihat [how-audits-work.md](how-audits-work.md)). Canary diisi dan ditawarkan ke agent.
6. Rapor disimpan, hash-nya dicatat ke `ReportRegistry`, dan job ditandai selesai dengan `reportId`.
7. Pemantau canary terus memeriksa saldo dompet jebakan. Kalau dikuras, rapor pengganti (Bahaya, `canary_dicuri`) dibuat dan ikut dicatat ke chain.

## Penyimpanan

SQLite di `data/cek-agent.db` menyimpan job, rapor (JSON utuh + kolom indeks), canary, pesanan audit, laporan dari pengguna, dan hasil uji akurasi. Migrasi tertanam di biner, jadi deploy tidak perlu mengirim berkas SQL.

Rapor bersifat tidak berubah. Pembaruan selalu dibuat sebagai rapor baru dengan `supersedes` yang menunjuk rapor lama. `report_hash` dihitung dari isi rapor tanpa `anchor_tx` dan `chain_id`, sehingga hash yang tercatat di chain bisa dicocokkan ulang.

## Chain

| Kontrak | Jaringan | Alamat |
|---|---|---|
| `ReportRegistry` | Monad testnet (10143) | `0x752C869878f836a7Ec3005188C40440Ef2356596` |
| `IdentityRegistry` (demo ERC-8004) | Monad testnet (10143) | `0x8Bc305D27413a5722612a94B84ee8907a3C5792C` |
| `ReportRegistry` lama | Ethereum Sepolia | `0x9CbDe420cB13961d023Da1b999d8AE98c1d4c0EE` |

Rapor tanpa `chain_id` adalah rapor lama (sebelum 28 November 2026) dan link explorer-nya tetap ke Sepolia. Kode kontrak ada di `contracts/src`, skrip deploy di `contracts/script/Deploy.s.sol`.

## Situs web

`web/` dibangun menjadi `web/dist`, lalu dilayani oleh `serve` (`WEB_DIST`). Halaman: beranda komik (`/`), audit mendalam (`/daftar`), ekstensi (`/ekstensi`), uji akurasi (`/akurasi`), admin (`/admin`, noindex), dan kerangka halaman rapor (`/r/index.html`, diisi server). `scripts/translate.mjs` membuat versi Inggris di `dist/en` dari kamus `src/i18n/en.json`. Detailnya ada di [frontend.md](frontend.md).
