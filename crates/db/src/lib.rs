//! Локальная база мира: открытие, миграции, зерно и настройки.
//!
//! Единственное место записи в мир. Ключи хранятся hex-строками, настройки —
//! JSON-значениями по ключам, чтобы новые поля появлялись без миграции схемы.

pub mod schema;

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::de::DeserializeOwned;
use westfolk_core::{Settings, WorldSeed};

pub use schema::SCHEMA_VERSION;

const META_SEED: &str = "world_seed";
const META_EPOCH: &str = "epoch";

const SETTING_N_ACTIVE: &str = "n_active";
const SETTING_KEY_PERIOD: &str = "key_period_secs";
const SETTING_TASTE: &str = "taste";
const SETTING_ALPHABETS: &str = "alphabets";
const SETTING_LANG: &str = "lang";
const SETTING_SMOOTHNESS: &str = "smoothness";

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("ошибка SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("ошибка JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("ошибка ввода-вывода: {0}")]
    Io(#[from] std::io::Error),
    #[error("ключ мира повреждён: {0}")]
    Key(#[from] westfolk_core::KeyError),
    #[error("в базе нет {0}, хотя мир уже создан")]
    MissingMeta(&'static str),
}

pub type Result<T> = std::result::Result<T, DbError>;

/// Мир: зерно и эпоха первого запуска. Из них выводится вся вселенная.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct World {
    pub seed: WorldSeed,
    pub epoch: i64,
}

impl World {
    pub fn seed_hex(&self) -> String {
        self.seed.to_hex()
    }
}

pub struct Db {
    conn: Connection,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Self::from_conn(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::from_conn(Connection::open_in_memory()?)
    }

    fn from_conn(conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", "ON")?;
        schema::apply(&conn)?;
        Ok(Self { conn })
    }

    /// Читает мир, а на первом запуске создаёт его: зерно из системной
    /// случайности и эпоха — текущая секунда.
    pub fn world(&self) -> Result<World> {
        match (self.meta_get(META_SEED)?, self.meta_get(META_EPOCH)?) {
            (Some(seed), Some(epoch)) => Ok(World {
                seed: WorldSeed::from_hex(&seed)?,
                epoch: epoch
                    .parse()
                    .map_err(|_| DbError::MissingMeta(META_EPOCH))?,
            }),
            (None, None) => self.create_world(),
            _ => Err(DbError::MissingMeta(META_EPOCH)),
        }
    }

    fn create_world(&self) -> Result<World> {
        let world = World {
            seed: WorldSeed::random(),
            epoch: now_unix(),
        };
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO meta(key, value) VALUES (?1, ?2), (?3, ?4)",
            rusqlite::params![
                META_SEED,
                world.seed_hex(),
                META_EPOCH,
                world.epoch.to_string()
            ],
        )?;
        tx.commit()?;
        Ok(world)
    }

    /// Настройки пользователя. Отсутствующие ключи берут значения по умолчанию,
    /// поэтому база старых версий открывается без миграции.
    pub fn settings(&self) -> Result<Settings> {
        let defaults = Settings::default();
        let settings = Settings {
            n_active: self.setting(SETTING_N_ACTIVE)?.unwrap_or(defaults.n_active),
            key_period_secs: self
                .setting(SETTING_KEY_PERIOD)?
                .unwrap_or(defaults.key_period_secs),
            taste: self.setting(SETTING_TASTE)?.unwrap_or(defaults.taste),
            alphabets: self
                .setting(SETTING_ALPHABETS)?
                .unwrap_or(defaults.alphabets),
            lang: self.setting(SETTING_LANG)?.unwrap_or(defaults.lang),
            smoothness: self
                .setting(SETTING_SMOOTHNESS)?
                .unwrap_or(defaults.smoothness),
        };
        Ok(settings.sanitized())
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<Settings> {
        let settings = settings.clone().sanitized();
        let tx = self.conn.unchecked_transaction()?;
        for (key, value) in [
            (SETTING_N_ACTIVE, serde_json::to_string(&settings.n_active)?),
            (
                SETTING_KEY_PERIOD,
                serde_json::to_string(&settings.key_period_secs)?,
            ),
            (SETTING_TASTE, serde_json::to_string(&settings.taste)?),
            (
                SETTING_ALPHABETS,
                serde_json::to_string(&settings.alphabets)?,
            ),
            (SETTING_LANG, serde_json::to_string(&settings.lang)?),
            (
                SETTING_SMOOTHNESS,
                serde_json::to_string(&settings.smoothness)?,
            ),
        ] {
            tx.execute(
                "INSERT INTO settings(key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                rusqlite::params![key, value],
            )?;
        }
        tx.commit()?;
        Ok(settings)
    }

    fn setting<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let Some(raw) = self.setting_raw(key)? else {
            return Ok(None);
        };
        Ok(serde_json::from_str(&raw).ok())
    }

    fn setting_raw(&self, key: &str) -> Result<Option<String>> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT value FROM settings WHERE key = ?1")?;
        let mut rows = statement.query([key])?;
        Ok(match rows.next()? {
            Some(row) => Some(row.get(0)?),
            None => None,
        })
    }

    fn meta_get(&self, key: &str) -> Result<Option<String>> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT value FROM meta WHERE key = ?1")?;
        let mut rows = statement.query([key])?;
        Ok(match rows.next()? {
            Some(row) => Some(row.get(0)?),
            None => None,
        })
    }
}

/// Автор в базе — минимальный набор для ленты.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorRow {
    pub id: i64,
    pub author_key: Option<String>,
    pub name: String,
}

/// Видео в базе: параметры лежат JSON-ом, тема и длительность дублируются
/// для запросов и сортировок.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoRow {
    pub id: i64,
    pub author_id: i64,
    pub video_key: String,
    pub theme: String,
    pub duration_ms: u32,
    pub params_json: String,
    pub caption: String,
    pub created_at: i64,
}

/// Данные для записи нового видео.
pub struct NewVideo<'a> {
    pub author_id: i64,
    pub video_key: &'a str,
    pub period_index: u64,
    pub slot: u32,
    pub content_type: &'a str,
    pub theme: &'a str,
    pub duration_ms: u32,
    pub params_json: &'a str,
    pub caption: &'a str,
    pub source: &'a str,
    pub created_at: i64,
}

impl Db {
    /// Создаёт автора по ключу, если его ещё нет, и возвращает id.
    pub fn ensure_author(
        &self,
        key_hex: &str,
        name: &str,
        origin: &str,
        created_at: i64,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO authors(author_key, name, origin, created_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(author_key) DO NOTHING",
            rusqlite::params![key_hex, name, origin, created_at],
        )?;
        self.conn
            .query_row(
                "SELECT id FROM authors WHERE author_key = ?1",
                [key_hex],
                |row| row.get(0),
            )
            .map_err(DbError::from)
    }

    /// Создаёт видео по ключу, если его ещё нет, и возвращает id.
    pub fn ensure_video(&self, video: &NewVideo<'_>) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO videos(author_id, video_key, period_index, slot, content_type, theme,
                                duration_ms, params, caption, source, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(video_key) DO NOTHING",
            rusqlite::params![
                video.author_id,
                video.video_key,
                video.period_index as i64,
                video.slot as i64,
                video.content_type,
                video.theme,
                video.duration_ms,
                video.params_json,
                video.caption,
                video.source,
                video.created_at
            ],
        )?;
        self.conn
            .query_row(
                "SELECT id FROM videos WHERE video_key = ?1",
                [video.video_key],
                |row| row.get(0),
            )
            .map_err(DbError::from)
    }

    /// Свежие видео вместе с авторами: основа ленты.
    pub fn feed_videos(&self, limit: u32) -> Result<Vec<(VideoRow, AuthorRow)>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT v.id, v.author_id, v.video_key, v.theme, v.duration_ms, v.params, v.caption,
                    v.created_at, a.id, a.author_key, a.name
             FROM videos v JOIN authors a ON a.id = v.author_id
             WHERE v.content_type != 'sound'
             ORDER BY v.created_at DESC, v.id ASC
             LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], |row| {
            Ok((
                VideoRow {
                    id: row.get(0)?,
                    author_id: row.get(1)?,
                    video_key: row.get(2)?,
                    theme: row.get(3)?,
                    duration_ms: row.get(4)?,
                    params_json: row.get(5)?,
                    caption: row.get(6)?,
                    created_at: row.get(7)?,
                },
                AuthorRow {
                    id: row.get(8)?,
                    author_key: row.get(9)?,
                    name: row.get(10)?,
                },
            ))
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)
    }
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Каталог данных мира. `WESTFOLK_DATA_DIR` перекрывает всё — нужно тестам и
/// переносу мира на флешке.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("WESTFOLK_DATA_DIR") {
        return PathBuf::from(dir);
    }
    os_data_dir().unwrap_or_else(|| PathBuf::from("."))
}

pub fn default_db_path() -> PathBuf {
    data_dir().join("westfolk.db")
}

#[cfg(target_os = "windows")]
fn os_data_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

#[cfg(not(target_os = "windows"))]
fn os_data_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
}

/// Тип для UI: зерно строкой и эпоха числом, без доступа к базе.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldSummary {
    pub seed_hex: String,
    pub epoch: i64,
}

impl From<World> for WorldSummary {
    fn from(world: World) -> Self {
        Self {
            seed_hex: world.seed_hex(),
            epoch: world.epoch,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use westfolk_core::{Alphabets, LangPref, TastePoint};

    fn temp_db(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("время идёт вперёд")
            .subsec_nanos();
        std::env::temp_dir().join(format!("westfolk-{tag}-{}-{nanos}.db", std::process::id()))
    }

    #[test]
    fn fresh_db_is_migrated() {
        let db = Db::open_in_memory().expect("база открывается");
        let version: i64 = db
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("версия схемы читается");
        assert_eq!(version, SCHEMA_VERSION);

        let mut statement = db
            .conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
            .expect("запрос схемы");
        let tables: Vec<String> = statement
            .query_map([], |row| row.get(0))
            .expect("таблицы читаются")
            .map(|row| row.expect("имя таблицы"))
            .collect();
        for expected in [
            "meta",
            "settings",
            "authors",
            "sounds",
            "videos",
            "sound_borrows",
            "likes",
            "comments",
            "follows",
            "views",
            "collections",
            "saved",
            "hashtags",
            "dms",
        ] {
            assert!(
                tables.iter().any(|table| table == expected),
                "нет таблицы {expected}"
            );
        }
    }

    #[test]
    fn world_is_created_once_and_stays_stable() {
        let db = Db::open_in_memory().expect("база открывается");
        let first = db.world().expect("мир создаётся");
        let second = db.world().expect("мир читается");
        assert_eq!(first, second);
        assert_eq!(first.seed_hex().len(), 64);
        assert!(first.epoch > 1_600_000_000);
    }

    #[test]
    fn settings_default_when_table_is_empty() {
        let db = Db::open_in_memory().expect("база открывается");
        assert_eq!(db.settings().expect("настройки"), Settings::default());
    }

    #[test]
    fn settings_roundtrip_and_sanitize() {
        let db = Db::open_in_memory().expect("база открывается");
        let wanted = Settings {
            n_active: 25,
            key_period_secs: 3600,
            taste: TastePoint { x: 0.9, y: 0.1 },
            alphabets: Alphabets { ru: 1.0, en: 3.0 },
            lang: LangPref::Ru,
            smoothness: 0.9,
        };
        let saved = db.save_settings(&wanted).expect("сохраняются");
        assert!((saved.alphabets.ru - 0.25).abs() < 1e-6);
        assert_eq!(db.settings().expect("читаются"), saved);
    }

    #[test]
    fn world_survives_reopen() {
        let path = temp_db("world");
        let first = {
            let db = Db::open(&path).expect("база открывается");
            db.world().expect("мир создан")
        };
        let second = {
            let db = Db::open(&path).expect("база открывается повторно");
            db.world().expect("мир читается")
        };
        assert_eq!(first, second);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn foreign_keys_reject_orphan_video() {
        let db = Db::open_in_memory().expect("база открывается");
        let attempt = db.conn.execute(
            "INSERT INTO videos(author_id, video_key, period_index, slot, content_type, theme,
                                duration_ms, params, caption, source, created_at)
             VALUES (999, 'k', 0, 0, 'video', 'noise', 1000, '{}', '', 'generated', 0)",
            [],
        );
        assert!(attempt.is_err(), "видео без автора не должно сохраняться");
    }
}
