-- Audit mendalam yang lunas dicek ulang otomatis tiap minggu: sisa jatah cek ulang dan jadwal berikutnya.
ALTER TABLE orders ADD COLUMN pantau_sisa INTEGER NOT NULL DEFAULT 0;
ALTER TABLE orders ADD COLUMN pantau_berikut TEXT;
CREATE INDEX orders_pantau ON orders (pantau_berikut) WHERE pantau_sisa > 0;
