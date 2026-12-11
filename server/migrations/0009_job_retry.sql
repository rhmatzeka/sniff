-- Job yang terpotong karena server dimulai ulang (deploy) diulang sekali dari awal; kolom ini menghitungnya.
ALTER TABLE jobs ADD COLUMN ulang INTEGER NOT NULL DEFAULT 0;
