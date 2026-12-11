-- Audit mendalam jadi langganan 30 hari: lencana berlaku sampai tanggal ini. Pesanan lama yang sudah
-- lunas mendapat 30 hari sejak dibayar.
ALTER TABLE orders ADD COLUMN aktif_sampai TEXT;
UPDATE orders SET aktif_sampai = strftime('%Y-%m-%dT%H:%M:%fZ', paid_at, '+30 days') WHERE paid_at IS NOT NULL;
