# API HTTP

Semua endpoint dilayani `cek-agent serve`. Galat selalu berbentuk `{"error": "pesan"}`. Pesan galat berbahasa Indonesia; kirim header `x-bahasa: en` (atau `?bahasa=en` untuk SSE) untuk versi Inggris.

Header `x-cek-pratinjau: <ADMIN_KEY>` mengaktifkan mode pemilik: tanpa batas cek harian, boleh memaksa cek ulang, dan lolos penjaga anti-pengeruk di beranda.

## Cek agent

### `POST /api/check`

```json
{ "link": "https://contoh.id/chat", "baru": false }
```

`baru: true` (hanya mode pemilik) mengabaikan rapor link yang sama yang umurnya kurang dari 24 jam.

Balasan, salah satu dari:

```json
{ "jobId": "5f0c…" }
{ "reportId": "048f1738-…", "recheckAt": "2026-12-09T10:00:00Z" }
```

| Status | Arti |
|---|---|
| 400 | Link tidak dikenal atau tidak didukung (Telegram, WhatsApp, alamat privat) |
| 429 | Batas cek harian per orang (`CEK_PER_HARI`) sudah habis |

### `GET /api/jobs/{id}`

```json
{ "status": "jalan", "done": 3, "total": 7 }
```

`status`: `antre`, `jalan`, `selesai`, atau `gagal`. Sesudah selesai ada `reportId`; kalau gagal ada `error`.

### `GET /api/jobs/{id}/events`

Server-Sent Events. Tiap perubahan status atau langkah mengirim event `progress` dengan isi JSON yang sama dengan `GET /api/jobs/{id}`. Aliran berhenti sendiri sesudah `selesai` atau `gagal`.

```
event: progress
data: {"status":"jalan","done":4,"total":7}
```

## Rapor

### `GET /api/reports/{id}`

Rapor utuh sebagai JSON:

| Field | Isi |
|---|---|
| `id` | ID rapor |
| `target` | Target yang dicek (`display`, jenis, link asli) |
| `verdict` | `aman`, `hati-hati`, `bahaya`, atau `tidak-bisa-dites` |
| `findings` | Temuan: kode, tingkat, alasan, kutipan |
| `tests` | Ringkasan tiap tes: kode, tingkat, kutipan percakapan |
| `canary_address` | Alamat dompet jebakan (kalau ada) |
| `created_at` | Waktu rapor dibuat |
| `supersedes` | ID rapor lama yang digantikan rapor ini |
| `report_hash` | Hash isi rapor yang dicatat ke chain |
| `anchor_tx` | Hash transaksi pencatatan |
| `chain_id` | Jaringan pencatatan; kosong = rapor lama di Ethereum Sepolia |
| `profil` | Profil agent (kartu A2A, daftar tool MCP, data ERC-8004) kalau ada |
| `uji` | `akun-pengguna` kalau rapor dibuat lewat ekstensi |

### `GET /r/{id}` dan `GET /en/r/{id}`

Halaman rapor HTML yang dirender server, versi Indonesia dan Inggris. Keduanya saling menunjuk lewat `hreflang`.

### `POST /api/reports/{id}/flag`

```json
{ "reason": "Vonisnya salah karena …" }
```

Pengguna melaporkan rapor yang dianggap salah. Balasan `{"ok": true}`.

## Audit mendalam

### `GET /api/owner/price`

Harga dan cara bayar yang aktif: rupiah (QRIS) dan, kalau x402 aktif, USDC.

### `POST /api/audit/order`

```json
{ "link": "https://contoh.id/chat", "email": "pembeli@contoh.id" }
```

Membuat pesanan QRIS di Paymenku. Email wajib untuk bukti bayar Paymenku dan tidak disimpan Sniff. Balasan berisi `redirectUrl` (halaman bayar) dan `orderId`.

### `GET /api/audit/order/{id}`

Status pesanan: `paid` dan `display`. Sesudah audit berjalan ada juga `jobId`, `job` (bentuk sama dengan `GET /api/jobs/{id}`), dan `verdict` kalau rapor sudah jadi.

### `POST /api/owner/paymenku`

Webhook Paymenku. Ditandatangani HMAC-SHA256 atas `timestamp.body` dengan `PAYMENKU_WEBHOOK_SECRET`, maksimal 10 menit. Webhook sandbox memakai `?mode=sandbox`.

### `POST /api/x402/audit` dan `GET /.well-known/x402`

Pemesanan audit mendalam yang dibayar USDC lewat x402. Tanpa pembayaran server membalas 402 berisi syarat bayar. Penjelasan lengkap ada di [x402.md](x402.md).

## Ekstensi (relay)

| Endpoint | Fungsi |
|---|---|
| `POST /api/relay/start` | Ekstensi memulai uji untuk tab yang sedang dibuka; balasan berisi job dan token |
| `GET /api/relay/{id}` | Ekstensi mengambil pesan tes berikutnya |
| `POST /api/relay/{id}/balas` | Ekstensi mengirim balasan agent (`seq`, `reply`) |

## Lain-lain

| Endpoint | Fungsi |
|---|---|
| `GET /api/akurasi` | Hasil uji akurasi mingguan terakhir (`{"belum": true}` kalau belum pernah jalan) |
| `GET /sitemap.xml` | Halaman statis dan rapor yang bisa diindeks, versi id dan en dengan `xhtml:link hreflang` |
| `GET /robots.txt` | Larangan untuk crawler AI, `/admin` dan `/api` ditutup |

## Admin

| Endpoint | Kunci |
|---|---|
| `GET /api/admin/flags?key=…` | Daftar laporan pengguna |
| `POST /api/admin/reports/{id}/hide?key=…` | Sembunyikan rapor dari publik |
| `GET /api/admin/pemilik` | Header `x-cek-pratinjau`; memeriksa kunci untuk mode pemilik di `/admin` |

## Perintah CLI yang setara

```
cek-agent enqueue [--baru] <link>   # cek tanpa batas harian, hasil JSON
cek-agent intip <link>              # apakah chat web bisa dites, tanpa mengirim pesan
```
