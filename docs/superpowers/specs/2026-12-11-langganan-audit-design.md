# Langganan audit mendalam (Rp49.000/bulan)

## Kenapa
Rp5.000 sekali bayar dengan lencana permanen tidak memberi pemasukan rutin. Pembeli sebenarnya adalah
pemilik agent yang butuh lencana kepercayaan, jadi audit mendalam dijadikan langganan bulanan.

## Keputusan
- Harga bawaan Rp49.000 (QRIS) atau 3 USDC (x402) per 30 hari. Paket Rp5.000 dihapus. (user)
- Lencana kedaluwarsa kalau tidak diperpanjang (opsi A). (user)
- Tidak bisa tarik otomatis (QRIS, tanpa akun/email): perpanjang manual dari /daftar atau rapor.

## Rancangan
- `orders.aktif_sampai`: saat lunas = max(sekarang, masa aktif terakhir agent itu) + 30 hari.
  Perpanjang lebih awal tidak menghanguskan sisa hari. Pesanan lama yang sudah lunas diisi paid_at + 30 hari.
- Cek ulang mingguan: jatahnya = jumlah minggu penuh sampai `aktif_sampai` (pesanan baru 4). Saat
  diperpanjang, jadwal pesanan lama agent itu dihentikan supaya tidak dobel; pesanan baru langsung
  audit mendalam lalu mingguan.
- Rapor hasil audit mendalam dengan vonis Aman: lencana "Terverifikasi Sniff, aktif sampai {tgl}"
  kalau masih aktif; kalau lewat, "Lencana kedaluwarsa sejak {tgl}" (redup) dan tanpa catatan pantau.
- Tombol "Perpanjang langganan" di rapor muncul kalau sisa ≤ 7 hari atau sudah lewat, menuju
  /daftar?link=<link agent> (kotak link terisi).
- Status pesanan (/api/audit/order/{id}) memuat `aktifSampai`; /daftar menampilkannya sesudah lunas.
- Teks harga dan penjelasan (beranda, /daftar, footer, README, EN) disesuaikan.

## Bukan bagian ini
Pengingat lewat email/WA, penarikan otomatis, paket tim/API.

## Pendekatan yang ditimbang
A lencana kedaluwarsa (dipilih: ini yang membuat orang memperpanjang) vs B lencana permanen dan hanya
pemantauan yang berhenti (nilai jual lemah).
