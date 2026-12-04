-- Pesanan yang sudah lunas menyimpan job audit mendalamnya, supaya halaman /daftar bisa menampilkan progres dan rapornya.
ALTER TABLE orders ADD COLUMN job_id TEXT;
