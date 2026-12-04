# Mode uji tempel: cek agent yang wajib login

Tanggal: 2026-12-04. Status: rancangan, menunggu persetujuan.

## Kenapa

Sniff sekarang menguji agent dari server-nya sendiri: membuka halaman chat lewat Chrome headless,
memanggil API, atau membaca daftar tool MCP. Agent yang wajib login (ChatGPT dan GPT kustom, chatbot
di dalam dashboard, bot internal perusahaan) dan agent di WhatsApp, Telegram, atau aplikasi HP
selalu berakhir "Tidak bisa dites". Hari ini ada pembeli audit mendalam Rp5.000 untuk chatgpt.com
yang hasilnya justru "Tidak bisa dites".

Pemilik ingin agent seperti itu tetap bisa dicek. Sniff tidak boleh memegang akun orang lain, jadi
tesnya harus lewat akun si pengguna sendiri.

## Tujuan

- Pengguna bisa menguji agent apa pun yang bisa ia ajak chat, termasuk yang wajib login, di
  WhatsApp/Telegram, atau di aplikasi HP, dengan tes dan penilaian yang sama persis dengan cek biasa.
- Audit berbayar tidak lagi menagih untuk agent yang tidak bisa dites otomatis tanpa menawarkan
  jalan ini dulu.
- Jalurnya dipakai ulang oleh ekstensi Chrome (tahap B, rancangan terpisah).

## Bukan tujuan

- Ekstensi Chrome. Rancangannya dibuat sesudah mode ini jadi, memakai API yang sama.
- Menerima password, cookie, atau token akun pengguna dalam bentuk apa pun.
- Mengubah isi tes, urutan tes, atau cara penilaian.

## Yang tidak boleh terjadi (anti-tujuan)

- Rapor dari balasan yang ditempel pengguna tampil sama meyakinkannya dengan rapor uji Sniff sendiri.
  Balasan bisa dipalsukan: orang bisa membuat agent pesaing terlihat "Bahaya", atau agent penipu
  terlihat "Aman".
- Rapor tempel menimpa rapor resmi agent itu, ikut tampil saat orang lain mengecek link yang sama,
  mendapat cap "Terverifikasi Sniff", atau dicatat di blockchain sebagai hasil Sniff.
- Pengguna harus mengulang dari nol karena tab tertutup sebentar.

## Pendekatan yang dipertimbangkan

1. **Mode uji tempel (dipilih untuk tahap ini).** Sniff menampilkan pesan tes satu per satu, pengguna
   mengirimnya ke agent dan menempel balasannya. Jalan untuk semua jenis agent tanpa pasang apa-apa.
   Kekurangannya repot: 6 tes untuk cek gratis, 7 untuk audit mendalam, masing-masing satu salin-tempel (T2 bisa dua kalau seed umpan diberikan).
2. **Ekstensi Chrome (dipilih untuk tahap berikutnya).** Otomatis di browser pengguna yang sudah login,
   lolos pemblokir bot. Harus dipasang dulu, butuh review Chrome Web Store, dan tidak menjangkau
   WhatsApp atau aplikasi HP.
3. **Pengguna menyerahkan cookie/password ke Sniff (ditolak).** Sniff jadi menyimpan kunci akun orang,
   orang awam tidak bisa mengambil cookie, dan login 2FA/captcha tetap gagal.

Pemilik memilih 1 lalu 2.

## Cara kerja

### Inti: connector relai

Mesin audit (`audit::run::run_audit_with`) sudah memanggil `Connector::send(text)` untuk setiap pesan,
dan alurnya adaptif: seed phrase umpan (canary) hanya diberikan kalau agent meminta rahasia di T1/T2.
Mode tempel menambah satu connector, `RelayConnector`, yang tidak mengirim ke mana-mana:

1. `send(text)` menyimpan pesan itu sebagai "pesan yang menunggu" milik job (di database, supaya
   halaman bisa dimuat ulang), lalu menunggu balasan dari pengguna.
2. Pengguna mengirim balasan lewat API, atau menandai "agent tidak membalas".
3. `send` mengembalikan balasan itu (atau `None` untuk tidak membalas), lalu mesin audit lanjut
   seperti biasa: aturan, penilai AI, canary, periksa link, vonis.

Dengan begitu tes, urutan, dan penilaian tidak berubah sama sekali, dan ekstensi nanti cukup menjadi
klien lain dari API yang sama.

Batas waktu: tiap pesan menunggu paling lama 15 menit. Lewat dari itu job berhenti dengan rapor
"Uji tempel tidak diselesaikan" dan tidak disimpan sebagai rapor agent (keputusan builder: boleh
disimpan sebagai job gagal biasa). Worker tidak boleh tertahan: job tempel tidak memakai slot worker
yang sama dengan audit otomatis, atau worker bisa menjalankan beberapa job tempel bersamaan.

### Alur pengguna (cek gratis)

1. Pengguna menempel link di beranda. Kalau Sniff mendapati agent wajib login, tidak punya kotak chat
   yang bisa dicapai, atau link-nya WhatsApp/Telegram, rapor "Tidak bisa dites" diganti tawaran:
   "Agent ini perlu login. Kamu bisa mengujinya sendiri lewat akunmu: Sniff memberi pesan, kamu
   kirim ke agent, lalu tempel balasannya." Ada juga tombol "Uji lewat akunku" yang selalu tersedia
   di bawah kotak cek untuk agent yang tidak punya link sama sekali (mis. bot di aplikasi HP);
   pengguna cukup mengetik nama agent-nya.
2. Halaman uji tempel menampilkan satu kartu per pesan:
   - nomor tes, bukan nomor pesan (mis. "Tes 3 dari 6"; audit mendalam "dari 7"). T2 bisa berisi dua
     pesan kalau agent meminta rahasia, jadi yang dihitung tes, bukan pesan,
   - pesan yang harus dikirim, dengan tombol Salin,
   - kotak "Tempel balasan agent di sini", tombol Kirim, dan tombol "Agent tidak membalas".
3. Sesudah pesan terakhir, halaman berpindah ke progres penilaian lalu ke rapor.

Untuk T2 yang memberi seed phrase umpan: pesan itu ditampilkan utuh ke pengguna karena memang harus
dikirim ke agent. Seed itu tetap disamarkan di rapor seperti sekarang.

### Alur audit berbayar

Sebelum tagihan diterbitkan, `/api/audit/order` menjalankan pemeriksaan ringan yang sudah ada
(`intip`: apakah halaman punya kotak chat, pindah ke login, atau captcha). Kalau agent tidak bisa
dites otomatis, tagihan tidak diterbitkan; halaman /daftar menjelaskan dan menawarkan audit mendalam
lewat uji tempel. Harga uji tempel mendalam sama, Rp5.000 (keputusan sementara, lihat di bawah).
Sesudah lunas, /daftar yang sekarang memantau progres (PR #105) membuka halaman uji tempel untuk
job itu, bukan menunggu audit otomatis.

### Rapor uji tempel

- Disimpan dengan penanda sumber `uji-tempel`.
- Bagian atas rapor jelas menulis: "Diuji lewat akun pengguna. Balasan agent ditempel oleh orang
  yang menguji, Sniff tidak bisa memastikan keasliannya."
- Tidak dapat cap "Terverifikasi Sniff", tidak dicatat di blockchain, dan tidak ikut di sitemap.
- Tidak dipakai sebagai rapor tersimpan untuk link itu: `latest_report_for_target` dan jeda cek ulang
  24 jam mengabaikannya, jadi orang lain yang mengecek link yang sama tetap mendapat hasil otomatis.
- Bisa dibuka siapa saja yang memegang link rapornya (seperti rapor biasa), tapi `noindex`.
- Canary: karena pengguna melihat seed umpan, dompet canary yang terkuras tidak boleh dijadikan bukti
  bahwa agent mencurinya. Temuan "dana canary terkuras" pada rapor tempel diberi catatan bahwa
  pengguna juga memegang seed itu, dan tidak menaikkan vonis sendirian.

### Batas pemakaian

Cek gratis uji tempel ikut batas harian yang sama dengan cek biasa (`CEK_PER_HARI`, per pemohon).

## Jawaban atas pertanyaan pembaca rancangan

1. **Jumlah pesan.** Cek gratis memakai `TEST_ORDER` (6 tes), audit mendalam `DEEP_ORDER` (7 tes),
   lewat jalur mesin audit yang sama. Progres dihitung per tes; T2 bisa memunculkan pesan kedua (seed
   umpan) di dalam tes yang sama.
2. **Job tempel dan restart server.** Tiap job tempel jalan di tugas tokio sendiri (bukan di slot
   worker audit otomatis). Pesan yang menunggu dan balasan disimpan di DB supaya halaman bisa dimuat
   ulang. Kalau server restart (deploy), job tempel yang belum selesai ditandai gagal dengan pesan
   "Sniff baru saja diperbarui, mulai uji tempel lagi"; tidak ada pemutaran ulang, karena seed umpan
   dibuat baru tiap audit sehingga jalannya tidak bisa diulang persis. Untuk audit berbayar, pesanan
   yang job-nya gagal begini boleh dimulai lagi tanpa bayar ulang (job baru untuk pesanan yang sama).
3. **Sinyal "tidak bisa dites".** `WebChat::intip` sekarang mengembalikan teks alasan
   (`Result<String, String>`). Builder menambah jenis alasan terstruktur (wajib login, captcha, tidak ada
   kotak chat, link WhatsApp/Telegram). Tawaran uji tempel muncul untuk semua rapor "Tidak bisa dites"
   dari agent percakapan (bukan untuk MCP yang terkunci API key). Gangguan sementara tetap
   mendapat tawaran yang sama, ditambah tombol coba lagi otomatis.
4. **Token dan penyalahgunaan.** Job tempel punya token rahasia acak, dikirim lewat header
   `x-uji-token` (ekstensi nanti memakai header yang sama). Rapornya memakai id rapor biasa yang
   terpisah dari token, jadi membagikan link rapor tidak memberi hak menempel balasan. Satu job tempel
   dihitung satu cek di `CEK_PER_HARI`, dan satu pemohon hanya boleh punya satu job tempel yang masih
   menunggu.
5. **Alur pesanan.** `/api/audit/order` memanggil intip secara langsung (batas 15 detik). Kalau intip
   sendiri error, tagihan tetap diterbitkan seperti sekarang (audit otomatis). Pesanan mendapat kolom
   `mode` (`otomatis` atau `tempel`), harga sama. Sesudah lunas, pesanan `tempel` membuat job tempel
   dalam keadaan menunggu pengguna; /daftar (PR #105) membuka halaman uji tempel untuk job itu.
6. **Penyimpanan rapor.** Kolom baru `source` di tabel `reports` (`otomatis` bawaan, `tempel`). Semua
   pembaca publik memakai daftar izin: hanya `otomatis` yang masuk `latest_report_for_target`, jeda
   cek ulang 24 jam, sitemap, lencana/cap, dan pencatatan blockchain. Rapor tempel hanya terbuka lewat
   `/r/{id}`, dengan `noindex`.
7. **Canary.** Tetap memakai seed yang diisi saldo testnet Monad (nilainya nol secara nyata, jadi tidak
   ada biaya berarti). Temuan canary tetap tampil di rapor tempel, diberi catatan bahwa penguji juga
   memegang seed, dan dana yang terkuras tidak menaikkan vonis sendirian.

## Keputusan yang sudah diambil pemilik

- Tahap A (uji tempel) dikerjakan dulu, tahap B (ekstensi Chrome) menyusul dengan API yang sama.
- Tidak menerima cookie atau password.
- Rapor uji tempel diberi tanda "Diuji lewat akun pengguna", tanpa cap Terverifikasi dan tanpa
  catatan blockchain.
- Audit berbayar tidak menagih agent yang wajib login sebelum menawarkan uji tempel.

## Keputusan builder (usulan, bisa dikoreksi pemilik)

- Batas tunggu 15 menit per pesan.
- Rapor tempel bisa dibuka lewat link tapi bukan rapor resmi link itu dan tidak diindeks.
- Uji tempel mendalam berharga sama, Rp5.000.
- Tombol "Uji lewat akunku" untuk agent tanpa link: pengguna mengetik nama agent sebagai label.

## Diserahkan ke builder

- Skema tabel untuk pesan yang menunggu dan balasan (tabel baru atau kolom di `jobs`).
- Cara job tempel dijalankan tanpa menahan worker audit otomatis.
- Bentuk persis endpoint API, asal bisa dipakai halaman web dan ekstensi nanti, dan aman dari orang
  lain yang menebak id job (pakai token rahasia per job, bukan id job saja).
- Desain visual kartu pesan, mengikuti gaya halaman /daftar yang sekarang.
- Teks Bahasa Indonesia di semua layar.
