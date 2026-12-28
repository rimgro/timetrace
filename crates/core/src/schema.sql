PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS frames (
    id                TEXT PRIMARY KEY,
    captured_at       TEXT NOT NULL,
    app               TEXT,
    window            TEXT,
    url               TEXT,
    document          TEXT,
    focused           INTEGER NOT NULL DEFAULT 1,
    device            TEXT,
    text              TEXT,
    text_source       TEXT NOT NULL DEFAULT 'none',
    snapshot_path     TEXT,
    content_hash      TEXT NOT NULL DEFAULT '',
    simhash           INTEGER NOT NULL DEFAULT 0,
    idle              INTEGER NOT NULL DEFAULT 0,
    trigger           TEXT NOT NULL DEFAULT 'timer',
    visual_hash       INTEGER NOT NULL DEFAULT 0,
    elements_json     TEXT NOT NULL DEFAULT '[]'
);
CREATE INDEX IF NOT EXISTS idx_frames_time ON frames(captured_at);
CREATE INDEX IF NOT EXISTS idx_frames_hash ON frames(content_hash, captured_at);

CREATE VIRTUAL TABLE IF NOT EXISTS frames_fts USING fts5(
    id UNINDEXED,
    text,
    app,
    window,
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TABLE IF NOT EXISTS ui_events (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    at      TEXT NOT NULL,
    kind    TEXT NOT NULL DEFAULT 'input',
    app     TEXT,
    window  TEXT,
    clicks  INTEGER NOT NULL DEFAULT 0,
    keys    INTEGER NOT NULL DEFAULT 0,
    scroll  INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_ui_events_at ON ui_events(at);

CREATE TABLE IF NOT EXISTS activity_signals (
    at TEXT PRIMARY KEY,
    sample TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS capture_events (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    at      TEXT NOT NULL,
    kind    TEXT NOT NULL,
    detail  TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_capture_events_at ON capture_events(at);

CREATE TABLE IF NOT EXISTS journal_windows (
    id              TEXT PRIMARY KEY,
    start_at        TEXT NOT NULL,
    end_at          TEXT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'pending',
    attempt         INTEGER NOT NULL DEFAULT 0,
    evidence_hash   TEXT NOT NULL DEFAULT '',
    prompt_version  TEXT NOT NULL DEFAULT '',
    model           TEXT NOT NULL DEFAULT '',
    error           TEXT,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL,
    UNIQUE(start_at, end_at)
);
CREATE INDEX IF NOT EXISTS idx_journal_windows_status ON journal_windows(status, end_at);

CREATE TABLE IF NOT EXISTS journal_cards (
    id                TEXT PRIMARY KEY,
    day               TEXT NOT NULL,
    start_at          TEXT NOT NULL,
    end_at            TEXT NOT NULL,
    active_minutes    INTEGER NOT NULL DEFAULT 0,
    title             TEXT NOT NULL,
    summary           TEXT NOT NULL DEFAULT '',
    detailed_summary  TEXT NOT NULL DEFAULT '',
    category          TEXT NOT NULL DEFAULT 'system',
    subcategory       TEXT,
    facts_json        TEXT NOT NULL DEFAULT '[]',
    conversations_json TEXT NOT NULL DEFAULT '[]',
    distractions_json TEXT NOT NULL DEFAULT '[]',
    apps_primary      TEXT,
    apps_secondary    TEXT,
    relation          TEXT NOT NULL DEFAULT 'unknown',
    state             TEXT NOT NULL DEFAULT 'final',
    producer          TEXT NOT NULL DEFAULT '',
    prompt_version    TEXT NOT NULL DEFAULT '',
    user_title        TEXT,
    user_category     TEXT,
    user_locked       INTEGER NOT NULL DEFAULT 0,
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL,
    window_id         TEXT
);
CREATE INDEX IF NOT EXISTS idx_cards_day ON journal_cards(day, start_at);
CREATE INDEX IF NOT EXISTS idx_cards_window ON journal_cards(window_id);

CREATE TABLE IF NOT EXISTS card_history AS
    SELECT *, '' AS archived_at FROM journal_cards WHERE 0;
CREATE INDEX IF NOT EXISTS history_time ON card_history(start_at,end_at);
CREATE TRIGGER IF NOT EXISTS archive_removed BEFORE DELETE ON journal_cards BEGIN
    INSERT INTO card_history SELECT *,strftime('%Y-%m-%dT%H:%M:%fZ','now')
        FROM journal_cards WHERE id=OLD.id;
END;
CREATE TRIGGER IF NOT EXISTS archive_edit BEFORE UPDATE OF user_title,user_category,user_locked ON journal_cards
WHEN OLD.user_title IS NOT NEW.user_title OR OLD.user_category IS NOT NEW.user_category OR OLD.user_locked IS NOT NEW.user_locked BEGIN
    INSERT INTO card_history SELECT *,strftime('%Y-%m-%dT%H:%M:%fZ','now')
        FROM journal_cards WHERE id=OLD.id;
END;

CREATE TABLE IF NOT EXISTS journal_recaps (
    day             TEXT PRIMARY KEY,
    summary         TEXT NOT NULL DEFAULT '',
    done_json       TEXT NOT NULL DEFAULT '[]',
    next_json       TEXT NOT NULL DEFAULT '[]',
    focus_note      TEXT NOT NULL DEFAULT '',
    card_lines_json TEXT NOT NULL DEFAULT '{}',
    cards_hash      TEXT NOT NULL DEFAULT '',
    status          TEXT NOT NULL DEFAULT 'ready',
    model           TEXT NOT NULL DEFAULT '',
    prompt_version  TEXT NOT NULL DEFAULT '',
    error           TEXT,
    generated_at    TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS journal_runs (
    id             TEXT PRIMARY KEY,
    kind           TEXT NOT NULL,
    model          TEXT NOT NULL,
    prompt_version TEXT NOT NULL,
    window_id      TEXT,
    input_chars    INTEGER NOT NULL DEFAULT 0,
    output_chars   INTEGER NOT NULL DEFAULT 0,
    latency_ms     INTEGER NOT NULL DEFAULT 0,
    ok             INTEGER NOT NULL DEFAULT 1,
    error          TEXT,
    created_at     TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_runs_time ON journal_runs(created_at);

CREATE TABLE IF NOT EXISTS categories (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    color       TEXT NOT NULL DEFAULT '#999999',
    description TEXT NOT NULL DEFAULT '',
    is_idle     INTEGER NOT NULL DEFAULT 0,
    is_system   INTEGER NOT NULL DEFAULT 1,
    sort_order  INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS journal_state (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);


CREATE TABLE IF NOT EXISTS focus_intentions (
    id          TEXT PRIMARY KEY,
    title       TEXT NOT NULL,
    project     TEXT,
    started_at  TEXT NOT NULL,
    ended_at    TEXT
);
CREATE INDEX IF NOT EXISTS idx_focus_intentions_active ON focus_intentions(ended_at, started_at);

CREATE TABLE IF NOT EXISTS focus_state (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    intention_id TEXT,
    relation     TEXT NOT NULL DEFAULT 'unknown',
    confidence   REAL NOT NULL DEFAULT 0,
    reason       TEXT NOT NULL DEFAULT '',
    observed_at  TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_focus_state_time ON focus_state(observed_at);

CREATE TABLE IF NOT EXISTS meetings (
    id            TEXT PRIMARY KEY,
    day           TEXT NOT NULL,
    start_at      TEXT NOT NULL,
    end_at        TEXT NOT NULL,
    title         TEXT NOT NULL DEFAULT '',
    app           TEXT NOT NULL DEFAULT '',
    participants  TEXT NOT NULL DEFAULT '[]',
    note          TEXT NOT NULL DEFAULT '',
    summary       TEXT NOT NULL DEFAULT '',
    detected      INTEGER NOT NULL DEFAULT 1,
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL,
    UNIQUE(start_at, app)
);
CREATE INDEX IF NOT EXISTS idx_meetings_day ON meetings(day, start_at);
