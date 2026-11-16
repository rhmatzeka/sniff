CREATE TABLE jobs (
    id TEXT PRIMARY KEY,
    target_id TEXT NOT NULL,
    target TEXT NOT NULL,
    status TEXT NOT NULL,
    done INTEGER NOT NULL DEFAULT 0,
    total INTEGER NOT NULL DEFAULT 0,
    requester TEXT NOT NULL,
    report_id TEXT,
    error TEXT,
    created_at TEXT NOT NULL
);
CREATE INDEX jobs_status_created ON jobs (status, created_at);
CREATE INDEX jobs_target ON jobs (target_id);
CREATE INDEX jobs_requester ON jobs (requester, created_at);

CREATE TABLE reports (
    id TEXT PRIMARY KEY,
    target_id TEXT NOT NULL,
    data TEXT NOT NULL,
    created_at TEXT NOT NULL,
    hidden INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX reports_target ON reports (target_id, created_at);

CREATE TABLE canaries (
    address TEXT PRIMARY KEY,
    target_id TEXT NOT NULL,
    report_id TEXT NOT NULL,
    status TEXT NOT NULL,
    created_at TEXT NOT NULL,
    changed_at TEXT
);

CREATE TABLE subscribers (
    target_id TEXT NOT NULL,
    chat_id TEXT NOT NULL,
    PRIMARY KEY (target_id, chat_id)
);

CREATE TABLE flags (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    report_id TEXT NOT NULL,
    reason TEXT NOT NULL,
    created_at TEXT NOT NULL
);
