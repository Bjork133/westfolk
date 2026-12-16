//! Схема мира и миграции.
//!
//! Версия схемы живёт в `PRAGMA user_version`. Каждая миграция применяется один
//! раз и только вперёд; откат не поддерживается, потому что база локальная и её
//! всегда можно удалить, потеряв только историю просмотров.

use rusqlite::Connection;

pub const SCHEMA_VERSION: i64 = 2;

pub fn apply(conn: &Connection) -> rusqlite::Result<()> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if current >= SCHEMA_VERSION {
        return Ok(());
    }
    if current < 1 {
        conn.execute_batch(SQL_V1)?;
    }
    if current < 2 {
        conn.execute_batch(SQL_V2)?;
    }
    conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    Ok(())
}

const SQL_V1: &str = r#"
CREATE TABLE IF NOT EXISTS meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS authors (
    id         INTEGER PRIMARY KEY,
    author_key TEXT UNIQUE,
    name       TEXT NOT NULL,
    avatar_seed TEXT,
    is_user    INTEGER NOT NULL DEFAULT 0 CHECK (is_user IN (0, 1)),
    origin     TEXT NOT NULL,
    popularity INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sounds (
    id              INTEGER PRIMARY KEY,
    sound_key       TEXT NOT NULL UNIQUE,
    author_id       INTEGER NOT NULL REFERENCES authors(id),
    recipe          TEXT NOT NULL,
    name            TEXT NOT NULL,
    origin_video_id INTEGER,
    created_at      INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS videos (
    id            INTEGER PRIMARY KEY,
    author_id     INTEGER NOT NULL REFERENCES authors(id),
    video_key     TEXT NOT NULL UNIQUE,
    period_index  INTEGER NOT NULL,
    slot          INTEGER NOT NULL,
    content_type  TEXT NOT NULL,
    theme         TEXT NOT NULL,
    duration_ms   INTEGER NOT NULL,
    params        TEXT NOT NULL,
    sound_id      INTEGER REFERENCES sounds(id),
    caption       TEXT NOT NULL DEFAULT '',
    source        TEXT NOT NULL,
    created_at    INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sound_borrows (
    video_id INTEGER NOT NULL REFERENCES videos(id),
    sound_id INTEGER NOT NULL REFERENCES sounds(id),
    PRIMARY KEY (video_id, sound_id)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS likes (
    video_id INTEGER NOT NULL REFERENCES videos(id),
    actor_id INTEGER NOT NULL REFERENCES authors(id),
    created_at INTEGER NOT NULL,
    PRIMARY KEY (video_id, actor_id)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS comments (
    id         INTEGER PRIMARY KEY,
    video_id   INTEGER NOT NULL REFERENCES videos(id),
    author_id  INTEGER NOT NULL REFERENCES authors(id),
    parent_id  INTEGER REFERENCES comments(id),
    body       TEXT NOT NULL,
    likes      INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS follows (
    follower_id INTEGER NOT NULL REFERENCES authors(id),
    followee_id INTEGER NOT NULL REFERENCES authors(id),
    created_at  INTEGER NOT NULL,
    PRIMARY KEY (follower_id, followee_id)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS views (
    id         INTEGER PRIMARY KEY,
    video_id   INTEGER NOT NULL REFERENCES videos(id),
    watched_ms INTEGER NOT NULL,
    at         INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS collections (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS saved (
    video_id      INTEGER PRIMARY KEY REFERENCES videos(id),
    collection_id INTEGER REFERENCES collections(id),
    at            INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS hashtags (
    video_id INTEGER NOT NULL REFERENCES videos(id),
    tag      TEXT NOT NULL,
    PRIMARY KEY (video_id, tag)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS dms (
    id        INTEGER PRIMARY KEY,
    author_id INTEGER NOT NULL REFERENCES authors(id),
    outgoing  INTEGER NOT NULL DEFAULT 0 CHECK (outgoing IN (0, 1)),
    body      TEXT NOT NULL,
    at        INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS videos_by_author ON videos(author_id, created_at DESC);
CREATE INDEX IF NOT EXISTS sounds_by_author ON sounds(author_id);
CREATE INDEX IF NOT EXISTS comments_by_video ON comments(video_id, created_at);
CREATE INDEX IF NOT EXISTS likes_by_video ON likes(video_id);
CREATE INDEX IF NOT EXISTS views_by_video ON views(video_id, at);
CREATE INDEX IF NOT EXISTS dms_by_author ON dms(author_id, at);
"#;

/// Вторая версия: у автора появляется расписание следующей публикации, чтобы
/// догон мира не зависел от того, сколько раз его запускали.
const SQL_V2: &str = r#"
ALTER TABLE authors ADD COLUMN next_publish_at INTEGER NOT NULL DEFAULT 0;
"#;
