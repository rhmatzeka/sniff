CREATE TABLE owners (
    target_id TEXT PRIMARY KEY,
    target TEXT NOT NULL,
    code TEXT NOT NULL,
    verified_at TEXT,
    paid_at TEXT,
    order_id TEXT,
    created_at TEXT NOT NULL
);
CREATE UNIQUE INDEX owners_order ON owners (order_id) WHERE order_id IS NOT NULL;

ALTER TABLE jobs ADD COLUMN deep INTEGER NOT NULL DEFAULT 0;
