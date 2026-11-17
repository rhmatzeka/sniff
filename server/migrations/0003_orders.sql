CREATE TABLE orders (
    order_id TEXT PRIMARY KEY,
    target_id TEXT NOT NULL,
    amount_idr INTEGER NOT NULL,
    redirect_url TEXT NOT NULL,
    created_at TEXT NOT NULL,
    paid_at TEXT
);
CREATE INDEX orders_target ON orders (target_id, created_at);

CREATE TABLE rate_events (
    scope TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX rate_events_scope ON rate_events (scope, created_at);
