-- Job dari ekstensi Sniff (balasan dibaca di browser pengguna): bukan job resmi link itu.
ALTER TABLE jobs ADD COLUMN relai INTEGER NOT NULL DEFAULT 0;
