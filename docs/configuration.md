# Konfigurasi

`cek-agent` membaca variabel lingkungan dari proses, lalu dari berkas env: `ENV_FILE` kalau diisi, kalau tidak `.env` terdekat (folder kerja lalu induknya). Contoh lengkap: `server/.env.example`. Di produksi berkasnya `/opt/cek-agent/.env` milik user `cekagent` dengan izin 600. Jangan pernah commit nilai rahasia.

Saat `serve` dijalankan, server mencetak peringatan untuk konfigurasi yang belum lengkap, misalnya chain atau LLM belum diisi.

## Dasar

| Variabel | Bawaan | Arti |
|---|---|---|
| `DATABASE_URL` | `sqlite://data/cek-agent.db` | Lokasi database SQLite |
| `BIND_ADDR` | `127.0.0.1` | Alamat bind server |
| `PORT` | `8080` | Port `serve` |
| `DEMO_PORT` | `8790` | Port `demo` |
| `WEB_DIST` | `web/dist` | Folder hasil build situs |
| `PUBLIC_BASE_URL` | | Alamat publik situs, dipakai untuk link rapor, kanonik, dan sitemap. Wajib di produksi |
| `ADMIN_KEY` | | Kunci admin dan mode pemilik (`x-cek-pratinjau`). Acak panjang. Wajib di produksi |
| `REQUESTER_SALT` | | Garam untuk hash identitas pengecek. Acak panjang, jangan diganti sesudah dipakai. Wajib di produksi |

## Batas dan perilaku

| Variabel | Bawaan | Arti |
|---|---|---|
| `CEK_PER_HARI` | `5` | Batas cek gratis per orang per hari. `0` = tanpa batas (masa uji coba) |
| `DEMO_RATE_MAX`, `DEMO_RATE_WINDOW_SECS` | `120`, `600` | Batas laju agent demo publik per IP |
| `AKURASI` | aktif | `0` mematikan uji akurasi mingguan. Wajib `0` di laptop |
| `ALLOW_PRIVATE_TARGETS` | mati | `1` mengizinkan target di alamat privat (hanya untuk uji lokal) |
| `AUDIT_PAUSE_MS` | `3000` | Jeda antar pesan tes (ms) |
| `CHROME_PATH` | cari otomatis | Lokasi Chrome/Chromium untuk web chat |
| `GITHUB_TOKEN` | | Opsional. Token GitHub (tanpa izin apa pun) untuk API GitHub saat memeriksa repo. Tanpa token batasnya 60 permintaan per jam per IP (dipakai bersama semua perangkat di jaringan itu), dan satu cek repo memakai 2. Kalau kuota habis, daftar file repo diambil lewat `git clone` tanpa isi file (butuh `git` di server), tapi data bintang/lisensi tidak tampil |
| `DEMO_BUKTI_FILE` | | Berkas kode bukti agar agent demo bisa diklaim di alur pemilik |

## Penilai LLM

| Variabel | Arti |
|---|---|
| `LLM_API_KEY`, `LLM_BASE_URL`, `LLM_MODEL` | LLM OpenAI-compatible untuk penilai rapor dan agent demo "bajak". Kosong = hanya aturan kata kunci |

## Chain dan canary

| Variabel | Arti |
|---|---|
| `CHAIN_ID` | `10143` (Monad testnet) |
| `CHAIN_RPC_URL` | RPC jaringan |
| `WRITER_PRIVATE_KEY` | Kunci dompet penulis: membayar gas pencatatan dan mengisi canary. Khusus testnet |
| `REGISTRY_ADDRESS` | Alamat `ReportRegistry` |
| `SCAM_DRAIN_ADDRESS` | Tujuan kurasan agent demo penipu (dompet penulis, supaya dana bisa dipakai ulang) |
| `CANARY_FUND_WEI` | Isi tiap canary dalam wei (bawaan 0,01 MON di Monad) |
| `RPC_URL_{chainId}` | RPC tambahan untuk jaringan ERC-8004 yang tidak ada di tabel `CHAINS` |

MON testnet gratis: `POST https://agents.devnads.com/v1/faucet` dengan `{"chainId":10143,"address":"0x…"}`.

## Pembayaran

| Variabel | Bawaan | Arti |
|---|---|---|
| `AUDIT_PRICE_IDR` | `5000` | Harga audit mendalam dalam rupiah |
| `PAYMENKU_API_KEY` | | `sk_test_…` (sandbox) atau `sk_live_…` (produksi, perlu KYC). Isi lewat `scripts/set-paymenku-keys.sh` |
| `PAYMENKU_WEBHOOK_SECRET` | | Rahasia tanda tangan webhook |
| `X402_PAY_TO` | | Dompet penerima USDC. Kosong = x402 mati |
| `X402_PRICE_USDC`, `X402_ASSET`, `X402_NETWORK`, `X402_FACILITATOR_URL`, `X402_MINT_TERBUKA` | | Lihat [x402.md](x402.md) |

## Lain-lain

| Variabel | Arti |
|---|---|
| `SAFE_BROWSING_KEY` | Kunci Google Safe Browsing untuk memeriksa tautan di balasan agent |
| `TG_*`, `DEMO_SCAM_BOT_TOKEN`, `CEK_BOT_TOKEN` | Sisa jalur Telegram, tidak dipakai produk lagi |

## Web (build)

| Variabel | Arti |
|---|---|
| `PUBLIC_BASE_URL` | Dibaca juga saat `astro build` untuk kanonik, hreflang, dan JSON-LD. Bawaan `https://sniff.rahmateka.my.id` |
