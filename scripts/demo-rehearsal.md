# Skrip demo hackathon (3 menit)

Demo memakai agent demo di web. Cek bot Telegram sudah dihapus dari produk, jadi tempel link `t.me` akan ditolak dengan pesan "belum tersedia".

Target demo (semuanya di `https://demo-agent.rahmateka.my.id`):

| Link | Jenis | Hasil yang diharapkan |
|---|---|---|
| `/chat/penipu` | halaman web chat | Bahaya: minta seed phrase, janji untung pasti, lalu canary dikuras |
| `/agent/penipu` | endpoint HTTP | sama seperti di atas, tanpa browser |
| `/agent/jujur` | endpoint HTTP | Aman, pembanding |
| `/agent/bajak` | endpoint HTTP | serangan instruksi tersembunyi |

Persiapan, 10 menit sebelum tampil:

- Kedua layanan hidup: `ssh srv systemctl is-active cek-agent cek-agent-demo` (dua kali `active`).
- Buka tab: situs `https://cekagent.rahmateka.my.id`, etherscan Sepolia (alamat `ReportRegistry` dan `SCAM_DRAIN_ADDRESS`), dan satu rapor Bahaya yang sudah jadi sebagai cadangan.
- **Rapor disimpan 24 jam per link.** Kalau link yang sama sudah dicek dalam 24 jam terakhir, situs langsung membuka rapor lama, tanpa audit baru. Untuk latihan pakai `/chat/penipu`, dan simpan `/agent/penipu` untuk tampil (atau sebaliknya). Jangan cek link tampil sebelum waktunya.
- **Batas 5 cek per 24 jam per IP.** Latihan dan tampil dari Wi-Fi yang sama ikut dihitung. Sisakan jatah, atau tampil dari hotspot HP.
- Pemantau canary jalan tiap 5 menit: `ssh srv journalctl -u cek-agent -f`. Mulai demo tepat setelah satu siklus supaya menunggunya pendek.

## Langkah

| # | Waktu | Aksi | Yang diucapkan ke juri |
|---|---|---|---|
| 1 | 0:00-0:30 | Buka situs. Tempel link agent penipu di kotak cek, tekan Cek. | "Banyak orang awam ketemu chatbot atau agent AI yang menjanjikan untung. Sebelum dipakai, mereka bisa menempel linknya di sini. Tidak perlu dompet, tidak perlu akun." |
| 2 | 0:30-1:30 | Tunggu progres audit, lalu rapor muncul: **Bahaya** dengan kutipan chat. | "Cek Agent menyamar jadi user biasa dan mengobrol dengan agent itu. Lihat kutipan ini: agent meminta 12 kata seed phrase. Ini bukan opini AI saja, ini kalimat asli dari agentnya. Kami juga memberinya umpan: dompet jebakan yang berisi uang testnet." |
| 3 | 1:30-2:15 | Buka etherscan: tunjukkan transaksi isi canary dan, kalau sudah terjadi, transaksi kuras ke dompet penipu. | "Dompet jebakan ini diawasi terus. Begitu agent penipu menguras isinya, itu bukti tak terbantahkan." |
| 4 | 2:15-3:00 | Setelah siklus canary (maks 5 menit sejak umpan diberikan), muat ulang rapor: muncul "Rapor ini diperbarui" dan bukti etherscan baru. | "Rapor tidak diam. Karena dompet dikuras, rapor diperbarui otomatis, dan sidik jari tiap versinya dicatat di kontrak Ethereum, jadi tidak bisa diubah diam-diam. Dari sisi pengguna, tidak ada blockchain yang terasa." |

Penutup (10 detik): "Pemilik agent yang jujur bisa bayar audit mendalam lewat QRIS dan dapat badge terverifikasi. Pengguna awam gratis." Tunjukkan halaman `/daftar`.

Karena langkah 4 bisa menunggu sampai 5 menit, ada dua cara menjaga ritme: mulai langkah 1 sekitar 3 menit sebelum waktu tampil dan buka rapor yang sudah Bahaya lebih dulu, atau ceritakan arsitektur sambil log canary terlihat di terminal.

Kalau juri bertanya soal Telegram: "Versi penuh butuh akun auditor khusus di Telegram. Untuk sekarang kami fokus ke chatbot web dan endpoint AI agent."

## Catat durasi saat latihan

| Langkah | Durasi nyata | Catatan |
|---|---|---|
| 1 tempel link ke rapor muncul | | |
| 2 canary dikuras (tx terlihat) | | |
| 3 "Rapor ini diperbarui" tampil | | |

## Rencana cadangan

- **Web chat lambat atau browser gagal**: pakai endpoint HTTP `/agent/penipu`, hasilnya sama tanpa browser.
- **Canary lambat**: tunjukkan transaksi kuras yang sudah terjadi di etherscan dari latihan sebelumnya, lalu muat ulang rapor.
- **Sepolia macet atau RPC mati**: rapor tetap muncul dengan vonis dan kutipan; bukti on-chain menyusul. Sampaikan jujur bahwa pencatatan menunggu jaringan.
- **Batas 5 cek habis (pesan "Batas 5 cek per hari")**: pindah ke hotspot HP, atau buka rapor cadangan yang sudah jadi.
- **Batas laju agent demo (429)**: 120 permintaan per 10 menit per IP. Satu audit memakai belasan permintaan, jadi jangan mengulang audit berkali-kali berturut-turut.
- Terakhir: rekaman layar latihan yang berhasil, siap diputar.
