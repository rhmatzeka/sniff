-- Pesanan audit mendalam bisa dibayar lewat QRIS (Paymenku) atau USDC (x402).
ALTER TABLE orders ADD COLUMN method TEXT NOT NULL DEFAULT 'qris';
-- Nominal USDC dalam unit atom (6 desimal); NULL untuk QRIS.
ALTER TABLE orders ADD COLUMN amount_usdc INTEGER;
ALTER TABLE orders ADD COLUMN payer TEXT;
-- Hash transaksi pelunasan (huruf kecil). Satu transaksi hanya boleh melunasi satu pesanan.
ALTER TABLE orders ADD COLUMN tx TEXT;
CREATE UNIQUE INDEX orders_tx ON orders (tx) WHERE tx IS NOT NULL;
-- Kunci pembayaran x402 ("pembayar:nonce", huruf kecil): tanda tangan yang dikirim ulang menunjuk
-- pesanan yang sama, tidak membuat pesanan baru.
ALTER TABLE orders ADD COLUMN nonce TEXT;
CREATE UNIQUE INDEX orders_nonce ON orders (nonce) WHERE nonce IS NOT NULL;
-- Klaim pelunasan: hanya satu permintaan yang memanggil settle untuk satu pesanan dalam semenit.
ALTER TABLE orders ADD COLUMN settling_at TEXT;
