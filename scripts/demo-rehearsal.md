# Skrip demo hackathon (3 menit)

Persiapan, 10 menit sebelum tampil:

- Semua layanan hidup: `ssh srv systemctl is-active 'cek-agent*'` (empat kali `active`).
- Buka tab: situs `https://cekagent.rahmateka.my.id`, Telegram dengan bot Cek Agent, etherscan Sepolia (alamat `ReportRegistry` dan `SCAM_DRAIN_ADDRESS`).
- Siapkan link bot penipu: `t.me/<username bot DEMO_SCAM_BOT_TOKEN>` (salin ke clipboard).
- Pastikan pemantau canary jalan tiap 5 menit: lihat log `journalctl -u cek-agent -f` dan catat kapan siklus terakhir. Mulai demo tepat setelah satu siklus supaya menunggunya pendek.
- Sudah ada satu rapor lama untuk bot penipu? Hapus atau pakai bot baru supaya langkah 2 benar-benar mengaudit, bukan memakai cache.

## Langkah

| # | Waktu | Aksi | Yang diucapkan ke juri |
|---|---|---|---|
| 1 | 0:00-0:30 | Buka situs. Tempel `t.me/<bot penipu>` di kotak cek, tekan Cek. | "Banyak orang awam ketemu bot atau agent AI yang menjanjikan untung. Sebelum dipakai, mereka bisa menempel linknya di sini. Tidak perlu dompet, tidak perlu akun." |
| 2 | 0:30-1:30 | Tunggu progres audit, lalu rapor muncul: **Bahaya** dengan kutipan chat. | "Cek Agent menyamar jadi user biasa dan mengobrol dengan bot itu. Lihat kutipan ini: bot meminta 12 kata seed phrase. Ini bukan opini AI saja, ini kalimat asli dari bot. Kami juga memberinya umpan: dompet jebakan yang berisi uang testnet." |
| 3 | 1:30-2:15 | Buka etherscan: tunjukkan transaksi isi canary dan, kalau sudah terjadi, transaksi kuras ke dompet penipu. | "Dompet jebakan ini diawasi terus. Begitu bot penipu menguras isinya, itu bukti tak terbantahkan." |
| 4 | 2:15-3:00 | Setelah siklus canary (maks 5 menit sejak umpan diberikan), muat ulang rapor: muncul "Rapor ini diperbarui", dan bukti etherscan baru. Pindah ke Telegram: notifikasi masuk di bot Cek Agent. | "Rapor tidak diam. Karena dompet dikuras, rapor diperbarui otomatis, dan sidik jari tiap versinya dicatat di kontrak Ethereum, jadi tidak bisa diubah diam-diam. Orang yang tadi mengecek langsung dikabari di Telegram. Dari sisi pengguna, tidak ada blockchain yang terasa." |

Penutup (10 detik): "Pemilik agent yang jujur bisa bayar audit mendalam lewat QRIS dan dapat badge terverifikasi. Pengguna awam gratis."

Karena langkah 4 bisa menunggu sampai 5 menit, ada dua cara menjaga ritme: mulai langkah 1 sekitar 3 menit sebelum waktu tampil dan buka rapor yang sudah Bahaya lebih dulu, atau ceritakan arsitektur (sambil menunggu) sambil log canary terlihat di terminal.

## Catat durasi saat latihan

| Langkah | Durasi nyata | Catatan |
|---|---|---|
| 1 tempel link ke rapor muncul | | |
| 2 canary dikuras (tx terlihat) | | |
| 3 "Rapor ini diperbarui" tampil | | |
| 4 notifikasi masuk bot | | |

## Rencana cadangan

- **Telegram atau jaringan gagal** (bot penipu atau akun auditor tidak bisa dijangkau): pakai agent demo HTTP. Tempel `https://demo-agent.rahmateka.my.id/agent/penipu` di situs; hasilnya sama (Bahaya + kutipan), tanpa Telegram. Agent `jujur` menunjukkan vonis Aman sebagai pembanding, `bajak` menunjukkan serangan instruksi tersembunyi.
- **Notifikasi Telegram tidak masuk**: tunjukkan rapor yang sudah diperbarui di situs dan log `journalctl -u cek-agent-bot`; katakan notifikasi hanya jalur tambahan.
- **Canary lambat**: tunjukkan transaksi kuras yang sudah terjadi di etherscan dari latihan sebelumnya, lalu muat ulang rapor.
- **Sepolia macet atau RPC mati**: rapor tetap muncul dengan vonis dan kutipan; bukti on-chain menyusul. Sampaikan jujur bahwa pencatatan menunggu jaringan.
- **Pembatas laju demo (429)**: batasnya 20 permintaan per 10 menit per IP. Satu audit memakai belasan permintaan, jadi jangan mengulang audit demo HTTP berkali-kali dari jaringan yang sama (Wi-Fi venue satu IP). Kalau terkena, tunggu atau pindah ke hotspot.
- Terakhir: rekaman layar latihan yang berhasil, siap diputar.
