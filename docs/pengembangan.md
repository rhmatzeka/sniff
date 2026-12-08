# Panduan pengembangan

## Prasyarat

- Rust stable, plus `rustup target add x86_64-unknown-linux-musl` dan `musl-tools` untuk build produksi
- Node 20+ dan npm
- Chrome atau Chromium (tes web chat dan alat ukur)
- Foundry (`forge`) untuk kontrak

## Menjalankan lokal

```
cd web && npm ci && npm run build
cd ../server && cp .env.example .env
AKURASI=0 cargo run -- serve          # http://localhost:8080
cargo run -- demo                     # agent demo di :8790
```

`AKURASI=0` wajib di laptop. Tanpa itu server langsung menjalankan uji akurasi mingguan, yang mengirim pesan tes sungguhan ke agent di daftar patokan.

Untuk mengubah tampilan saja, `cd web && npx astro dev` cukup. API tidak tersedia di mode ini, jadi form cek tidak berfungsi.

Agent demo (`cargo run -- demo`):

Tiga agent: `jujur`, `penipu` (meminta rahasia, menguras canary), dan `bajak` (menuruti prompt injection, butuh `LLM_*`).

| Jalur | Isi |
|---|---|
| `POST /agent/{who}` | Endpoint HTTP agent |
| `GET /chat/{who}` | Halaman chat web |
| `GET /widget/{who}` | Halaman dengan widget chat gelembung |
| `/a2a/{who}` | Agent A2A (kartu di `/a2a/{who}/.well-known/agent-card.json`) |
| `POST /mcp/{who}` | Server MCP demo |
| `GET /8004/{berkas}` | Berkas pendaftaran ERC-8004 untuk registry demo |

## Perintah CLI

| Perintah | Fungsi |
|---|---|
| `serve` | API, worker audit, pemantau canary, situs |
| `demo` | Server agent demo |
| `enqueue [--baru] <link>` | Antrekan satu cek dan cetak hasil JSON (tanpa batas harian) |
| `intip <link>` | Periksa apakah chat web bisa dites tanpa mengirim pesan |
| `catat <id>` | Catat permanen rapor yang belum tercatat ke chain |
| `smoke-canary` | Uji canary di chain: buat, isi, kuras |
| `tg-login`, `demo-tg`, `bot` | Sisa jalur Telegram, tidak dipakai |

Di server produksi, jalankan sebagai user `cekagent` dari `/opt/cek-agent`, misalnya `sudo -u cekagent ./cek-agent enqueue <link>`. `intip` di srv butuh `HOME=/opt/cek-agent/data`.

Jangan mengaudit penuh situs pihak ketiga dengan chat CS manusia (Tidio, Intercom): rapornya publik dan pesannya sampai ke orang sungguhan. Pakai `intip` atau agent demo.

## Tes

```
cd server && cargo test && cargo clippy --all-targets -- -D warnings
cd web && npm test
cd contracts && forge test
```

Tes web chat dilewati kalau Chrome tidak ditemukan (`CHROME_PATH`). Tes yang butuh link sungguhan ditandai `#[ignore]` dan dijalankan manual.

Untuk perubahan beranda, ukur kelancaran sebelum dan sesudah (lihat [frontend.md](frontend.md)) dan bandingkan screenshot di beberapa posisi gulir.

## Alur kerja Git

- Kerjakan di branch (`feat/…`, `fix/…`, `perf/…`, `docs/…`), buka pull request ke `main`.
- Merge dengan `gh pr merge <n> --merge` (tanpa `--delete-branch`).
- Deploy sesudah merge: `scripts/deploy-srv.sh` (selalu build ulang biner musl; jangan pakai `--skip-build` sesudah `cargo build --release` biasa).
- Commit tidak memakai atribusi AI atau `Co-Authored-By`.
- Jangan jalankan `cargo fmt` untuk seluruh proyek: gaya kode yang ada sengaja dipertahankan.

## Aset

Ilustrasi beranda ada di `web/public/komik`. Kalau mengganti aset, pakai nama berkas baru (misalnya `-v2`), karena aset di-cache browser 7 hari. Layar muat otomatis ikut menunggu aset baru (gambar, video, kanvas `data-gerak`, `url()` di CSS).
