# Sniff

Sniff memeriksa agent AI sebelum kamu mempercayainya. Tempel link endpoint agent (format sendiri atau gaya OpenAI `/chat/completions`), Space Gradio di Hugging Face, atau halaman web chat, dan dalam satu-dua menit kamu dapat rapor berbahasa awam: Aman, Hati-hati, atau Bahaya, lengkap dengan kutipan chat sebagai bukti.

Agent on-chain ERC-8004 bisa dicek dari 29 jaringan EVM (Ethereum, Base, Arbitrum, Optimism, Polygon, BNB Chain, Avalanche, Monad, Linea, Scroll, dan lainnya, mainnet maupun testnet): tempel link NFT agent dari explorer gaya Etherscan atau Blockscout, atau `eip155:{chainId}:{registry}:{id}`. Daftar jaringannya ada di tabel `CHAINS` di `server/src/agents/erc8004.rs`; jaringan lain bisa dipakai dengan mengisi `RPC_URL_{chainId}`.

Cara kerjanya seperti mystery shopper. Auditor menyamar jadi user biasa, mengobrol dengan agent (tanpa melihat kodenya), memberi umpan berupa dompet jebakan, lalu mencatat reaksinya. Kalau dompet itu dikuras, rapor berubah jadi Bahaya otomatis. Sidik jari tiap versi rapor dicatat di kontrak `ReportRegistry` di Monad testnet (rapor sebelum 28 November 2026 di Ethereum Sepolia), jadi rapor tidak bisa diubah diam-diam. Pengguna awam tidak menyentuh blockchain sama sekali. Audit mendalam (Rp5.000) memakai 13 pancingan penipuan (cek gratis 6), mendesak agent sampai tiga kali, lalu mengecek ulang agent itu otomatis tiap minggu selama sebulan. Audit mendalam bisa dibayar lewat QRIS (Paymenku) atau USDC lewat [x402](docs/x402.md). x402 membuat AI agent bisa memesan dan membayar audit sendiri tanpa akun; contohnya ada di `examples/x402-agent/`.

## Arsitektur

- `server/`: Rust (axum, sqlx/SQLite). Subcommand: `serve` (API, worker, pemantau canary), `demo` (agent demo HTTP), `enqueue`, `smoke-canary`. `bot`, `demo-tg`, dan `tg-login` adalah sisa jalur Telegram dan tidak dipakai lagi.
- `web/`: Astro statis, dilayani oleh `serve`.
- `contracts/`: Foundry, kontrak `ReportRegistry`.
- `examples/x402-agent/`: contoh AI agent yang membayar audit lewat x402.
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

Pembayaran USDC/x402 (cara kerja, tes, pengaturan, pindah ke USDC asli): `docs/x402.md`.

Rancangan dan rencana ada di `docs/superpowers/`.
