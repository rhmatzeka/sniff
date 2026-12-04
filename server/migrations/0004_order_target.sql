-- Audit mendalam bisa dipesan untuk agent siapa saja (tanpa bukti pemilik): pesanan menyimpan targetnya sendiri.
ALTER TABLE orders ADD COLUMN target TEXT;
