-- Uji akurasi mingguan: daftar agent patokan (resmi = harus Aman, penipu demo = harus tertangkap)
-- dicek ulang otomatis; tiap putaran dan job-nya dicatat di sini.
CREATE TABLE uji_akurasi (
    id TEXT PRIMARY KEY,
    dibuat TEXT NOT NULL,
    dikabari INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE uji_akurasi_item (
    uji_id TEXT NOT NULL REFERENCES uji_akurasi (id),
    urutan INTEGER NOT NULL,
    job_id TEXT,
    PRIMARY KEY (uji_id, urutan)
);
