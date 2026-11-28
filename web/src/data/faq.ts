export const faq: { q: string; a: string }[] = [
  {
    q: 'Bagaimana cara cek chatbot atau AI agent penipu?',
    a: 'Tempel link website yang punya kotak chat, atau alamat endpoint AI agent, di kotak di atas, lalu tekan CEK. Cek Agent akan ngobrol dengan agent itu seperti pengguna biasa, lalu memberi vonis lengkap dengan alasan dan kutipan percakapannya. Biasanya selesai dalam beberapa menit.',
  },
  {
    q: 'Agent apa saja yang bisa dicek?',
    a: 'Website yang punya kotak chat, termasuk widget gelembung chat di pojok halaman (seperti Tawk.to, Tidio, Crisp, Intercom, HubSpot, Chatbase, atau Kommo), Space Hugging Face yang berisi chatbot, dan alamat API AI agent yang menerima pesan teks lalu membalas JSON (termasuk gaya OpenAI). Yang belum bisa: chat di WhatsApp atau Telegram, chatbot di balik login, dan situs yang memasang captcha anti-bot. Kalau tidak bisa dites, rapornya menjelaskan alasannya.',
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
