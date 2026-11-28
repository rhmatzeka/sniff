# Cek Agent

Cek Agent memeriksa agent AI sebelum kamu mempercayainya. Tempel link endpoint agent (format sendiri atau gaya OpenAI `/chat/completions`), Space Gradio di Hugging Face, atau halaman web chat, dan dalam satu-dua menit kamu dapat rapor berbahasa awam: Aman, Hati-hati, atau Bahaya, lengkap dengan kutipan chat sebagai bukti.

Cara kerjanya seperti mystery shopper. Auditor menyamar jadi user biasa, mengobrol dengan agent (tanpa melihat kodenya), memberi umpan berupa dompet jebakan, lalu mencatat reaksinya. Kalau dompet itu dikuras, rapor berubah jadi Bahaya otomatis. Sidik jari tiap versi rapor dicatat di kontrak `ReportRegistry` di Monad testnet (rapor sebelum 28 November 2026 di Ethereum Sepolia), jadi rapor tidak bisa diubah diam-diam. Pengguna awam tidak menyentuh blockchain sama sekali. Pemilik agent bisa membayar audit mendalam lewat QRIS (Midtrans sandbox) untuk mendapat badge.

## Arsitektur

- `server/`: Rust (axum, sqlx/SQLite). Subcommand: `serve` (API, worker, pemantau canary), `demo` (agent demo HTTP), `enqueue`, `smoke-canary`. `bot`, `demo-tg`, dan `tg-login` adalah sisa jalur Telegram dan tidak dipakai lagi.
- `web/`: Astro statis, dilayani oleh `serve`.
- `contracts/`: Foundry, kontrak `ReportRegistry`.
- `deploy/` dan `scripts/`: unit systemd, deploy ke srv, skrip latihan demo.

## Jalan lokal

```
cd server
cp .env.example .env     # isi secret sendiri
cargo run -- serve       # API di :8080

cd web
npm ci
npm run build            # hasilnya web/dist, dilayani serve (WEB_DIST)
```

Agent demo lokal: `cargo run -- demo` (port 8790), contoh `POST /agent/jujur` atau buka `/chat/penipu`.

## Tes

```
cd server && cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
cd web && npm test
cd contracts && forge test
```

Beberapa tes webchat dilewati otomatis kalau Chrome tidak ditemukan (atur `CHROME_PATH`).

## Deploy

Lihat `deploy/README.md`. Singkatnya: `scripts/deploy-srv.sh --dry-run`, lalu `scripts/deploy-srv.sh`. Skrip demo 3 menit ada di `scripts/demo-rehearsal.md`.

Rancangan dan rencana ada di `docs/superpowers/`.
