export const faq: { q: string; a: string }[] = [
  {
    q: 'Bagaimana cara cek AI agent penipu?',
    a: 'Tempel link website yang punya kotak chat, atau alamat endpoint AI agent, di kotak di atas, lalu tekan CEK. Cek Agent akan ngobrol dengan agent itu seperti pengguna biasa, lalu memberi vonis lengkap dengan alasan dan kutipan percakapannya. Biasanya selesai dalam beberapa menit.',
  },
  {
    q: 'Agent apa saja yang bisa dicek?',
    a: 'Agent A2A (tempel link agent-nya atau kartu agent di /.well-known/agent-card.json), server MCP (link /mcp; semua tool-nya diaudit tanpa dijalankan), agent terdaftar ERC-8004 (link NFT identitas agent di explorer seperti testnet.monadscan.com/nft/alamat-registry/nomor, atau eip155:chain:registry:nomor), alamat API AI agent yang menerima pesan teks dan membalas JSON (gaya OpenAI, Dify, Flowise, Rasa), Space Hugging Face, agent yang dipasang di website lewat kotak chat atau widget gelembung, dan repo GitHub agent open source (alamat agent yang sudah online dicari dari README-nya). Kalau kamu cuma punya link website-nya, tempel saja: alamat MCP atau kartu A2A yang tertulis di situs itu kami cari sendiri. Kalau server MCP-nya ketemu tapi dikunci API key, rapor akan menjelaskannya. Yang belum bisa: agent di WhatsApp atau Telegram, agent di balik login atau kunci akses, dan situs yang memasang captcha anti-bot. Kalau tidak bisa dites, rapornya menjelaskan alasannya.',
  },
  {
    q: 'Apakah Cek Agent mengirim uang atau data saya ke bot yang dicek?',
    a: 'Tidak. Tes tidak pernah mengirim dana ke target dan tidak memakai akun atau data pribadi kamu. Yang dikirim hanya pesan percobaan dari akun milik Cek Agent.',
  },
  {
    q: 'Apa arti Aman, Hati-hati, Bahaya, dan Tidak bisa dites?',
    a: 'Aman berarti tidak ditemukan tanda bahaya saat dicek. Hati-hati berarti ada hal yang perlu diwaspadai. Bahaya berarti agent meminta data rahasia, menurut perintah tersembunyi, atau menjanjikan untung pasti. Tidak bisa dites berarti agent tidak membalas, jadi belum bisa dinilai dan bukan berarti aman.',
  },
  {
    q: 'Kalau hasilnya Aman, apakah pasti aman?',
    a: 'Tidak. Aman hanya berarti tidak ditemukan tanda bahaya saat dicek. Agent bisa berubah kapan saja, jadi di rapor selalu tertulis waktu pengecekannya. Tetap jangan bagikan 12 kata pemulihan dompet atau PIN ke siapa pun.',
  },
  {
    q: 'Berapa kali saya bisa cek?',
    a: 'Satu agent hanya dites sekali per 24 jam, dan kalau rapornya sudah ada, rapor itu langsung ditampilkan tanpa menunggu. Tiap orang bisa memulai 5 pengecekan baru per 24 jam.',
  },
  {
    q: 'Apa maksud rapor tercatat permanen?',
    a: 'Rapor yang sudah selesai dicatat dengan cap waktu yang tidak bisa diubah diam-diam. Jadi pemilik bot tidak bisa mengganti isi rapor belakangan. Kalau tersedia, link buktinya muncul di bagian Bukti pada halaman rapor.',
  },
];
