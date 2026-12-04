# Ekstensi Sniff: cek agent yang wajib login

Tanggal: 2026-12-04. Status: disetujui pemilik ("oke sip, buatin").

## Kenapa

Sniff menguji agent dari server-nya sendiri, jadi agent yang wajib login (ChatGPT dan GPT kustom,
chatbot di dalam dashboard) selalu berakhir "Tidak bisa dites". Hari ini ada pembeli audit mendalam
Rp5.000 untuk chatgpt.com yang hasilnya "Tidak bisa dites". Pemilik ingin agent seperti itu bisa
dicek dengan cara yang gampang untuk orang awam, tanpa memberikan password ke Sniff, dan tanpa
membuka daftar pesan tes (rahasia dapur).

## Tujuan

- Pengguna membuka agent yang sudah ia login-i, klik ikon Sniff, klik "Cek agent ini", lalu menonton.
  Ekstensi mengetik pesan tes dan membaca balasan sendiri; rapor terbuka di akhir.
- Tes dan penilaian sama persis dengan cek otomatis (mesin `audit::run` yang sama).
- Audit berbayar tidak menagih agent yang ketahuan wajib login; /daftar mengarahkan ke ekstensi.
- Bisa dipasang di Chrome pemilik hari ini tanpa bayar (Load unpacked); toko ekstensi menyusul.

## Bukan tujuan (versi ini)

- Audit mendalam berbayar lewat ekstensi. Ekstensi menjalankan cek gratis (6 tes).
- Mode salin-tempel manual (dibatalkan pemilik: membuka pesan tes ke pengguna).
- WhatsApp, Telegram, aplikasi HP.
- Menerima cookie/password dalam bentuk apa pun.

## Anti-tujuan

- Daftar pesan tes ikut tersimpan di kode ekstensi. Pesan diambil dari server satu per satu.
- Rapor hasil ekstensi tampil sama meyakinkannya dengan rapor uji Sniff sendiri, menimpa rapor resmi
  link itu, mendapat cap Terverifikasi, atau dicatat di blockchain. Balasan lewat browser pengguna
  bisa saja dipalsukan.
- Orang awam harus memahami MCP, bookmark, atau Mode Developer untuk memakainya (kecuali pemasangan
  pertama di laptop pemilik, yang dikerjakan untuknya).

## Pendekatan yang dipertimbangkan

1. Mode salin-tempel: semua agent, tanpa pasang apa-apa. Ditolak: membuka pesan tes, ribet.
2. Bookmarklet: tanpa review toko. Ditolak: pemilik tidak paham bookmark, terlalu rumit.
3. **Ekstensi Chrome (dipilih).** Otomatis di browser yang sudah login. Dipasang di laptop pemilik
   lewat Load unpacked dulu; Chrome Web Store (US$5) / Edge / Firefox (gratis) menyusul.

## Cara kerja

### Server: job relai

- `RelayConnector` mengimplementasikan `Connector`: `send(text)` menaruh pesan sebagai "pesan
  berikutnya" untuk job itu lalu menunggu balasan dari ekstensi (paling lama 3 menit per pesan, lewat
  dari itu = agent diam). Status disimpan di memori proses (hub relai); restart server = job putus,
  ekstensi menampilkan "Sniff baru diperbarui, coba lagi".
- Job relai jalan di tugas tokio sendiri, tidak memakai antrean worker otomatis.
- API (semua JSON, CORS tidak dibutuhkan karena dipanggil dari service worker ekstensi):
  - `POST /api/relay/start` `{url, title}` → `{job, token, total}`. Ikut batas cek harian yang sama
    dengan `/api/check` (per pemohon) dan satu job relai aktif per pemohon.
  - `GET /api/relay/{job}` header `x-uji-token` → salah satu:
    `{state:"kirim", seq, text, step, total}`, `{state:"tunggu", step, total}` (server sedang menilai
    atau menyiapkan pesan), `{state:"selesai", reportId}`, `{state:"gagal", error}`.
  - `POST /api/relay/{job}/balas` header `x-uji-token` `{seq, reply}` (`reply: null` = agent diam).
- Akhir job: rapor dibangun seperti biasa, diberi penanda `uji: "akun-pengguna"`, disimpan, tanpa
  pencatatan blockchain dan tanpa canary yang dipantau.

### Rapor "diuji lewat akun pengguna"

- Field baru `Report.uji: Option<String>` (dilewati saat kosong, jadi hash rapor lama tetap).
- `latest_report_for_target` (dipakai cek ulang 24 jam) dan sitemap hanya membaca rapor tanpa `uji`.
- Halaman `/r/{id}` menampilkan pita: "Diuji lewat akun pengguna dengan ekstensi Sniff. Balasan agent
  dibaca di browser orang yang menguji; Sniff tidak bisa memastikan keasliannya." Halaman `noindex`,
  tanpa cap Terverifikasi, tanpa bagian catatan blockchain.

### Ekstensi (folder `extension/`, Manifest V3)

- Izin: `activeTab`, `scripting`, dan host `https://sniff.rahmateka.my.id/*`. Tidak membaca tab lain.
- Popup: logo Sniff, tombol "Cek agent ini", penjelasan singkat. Klik → service worker menyuntik
  skrip ke tab aktif.
- Skrip di halaman: panel melayang kecil bergaya Sniff ("Sniff sedang mengecek agent ini · Tes 2 dari
  6 · Jangan tutup tab ini"), mencari kotak chat dengan logika yang sama dengan `webchat.rs`
  (FIND_INPUT, CLICK_SUBMIT, GENERATING, extract_reply), mengetik lewat `execCommand('insertText')`,
  mengirim dengan Enter lalu tombol kirim, menunggu balasan selesai, lalu melapor ke server lewat
  service worker. Di akhir: tombol "Buka rapor".
- Kalau kotak chat tidak ketemu: panel bilang "Kotak chat tidak ketemu. Buka halaman chat agent-nya
  dulu, lalu klik Sniff lagi."

### Situs

- Rapor "Tidak bisa dites" karena wajib login / captcha menampilkan saran: "Agent ini perlu login.
  Cek lewat akunmu sendiri dengan ekstensi Sniff" + link ke `/ekstensi`.
- Halaman `/ekstensi`: unduh ekstensi + 3 langkah pasang bergambar sederhana.
- `/api/audit/order`: untuk link web, intip dulu (batas 15 detik). Wajib login atau captcha → tidak
  menerbitkan tagihan, balas `{needExtension:true, error}`; /daftar menampilkan saran ekstensi. Intip
  error/tidak yakin → tagihan tetap terbit seperti sekarang.

## Keputusan builder (bisa dikoreksi)

- Batas tunggu balasan 3 menit per pesan (manusia tidak terlibat, ekstensi yang menunggu).
- Ekstensi hanya cek gratis di versi ini.
- Job relai disimpan di memori; restart = ulang.
