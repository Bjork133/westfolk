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
const SETTING_ENGLISH: &str = "english_chance";
const SETTING_LANG: &str = "lang";
const SETTING_SMOOTHNESS: &str = "smoothness";
const SETTING_VOLUME: &str = "volume";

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
            english_chance: self
                .setting(SETTING_ENGLISH)?
                .unwrap_or(defaults.english_chance),
            lang: self.setting(SETTING_LANG)?.unwrap_or(defaults.lang),
            smoothness: self
                .setting(SETTING_SMOOTHNESS)?
                .unwrap_or(defaults.smoothness),
            volume: self.setting(SETTING_VOLUME)?.unwrap_or(defaults.volume),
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
                SETTING_ENGLISH,
                serde_json::to_string(&settings.english_chance)?,
            ),
            (SETTING_LANG, serde_json::to_string(&settings.lang)?),
            (
                SETTING_SMOOTHNESS,
                serde_json::to_string(&settings.smoothness)?,
            ),
            (SETTING_VOLUME, serde_json::to_string(&settings.volume)?),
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
    /// Звук видео: id, рецепт и имя, если звук сохранён отдельной сущностью.
    pub sound_id: Option<i64>,
    pub sound_recipe: Option<String>,
    pub sound_name: Option<String>,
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
                    v.created_at, s.id, s.recipe, s.name, a.id, a.author_key, a.name
             FROM videos v
             JOIN authors a ON a.id = v.author_id
             LEFT JOIN sounds s ON s.id = v.sound_id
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
                    sound_id: row.get(8)?,
                    sound_recipe: row.get(9)?,
                    sound_name: row.get(10)?,
                },
                AuthorRow {
                    id: row.get(11)?,
                    author_key: row.get(12)?,
                    name: row.get(13)?,
                },
            ))
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)
    }
}

/// Всё, что интерфейсу нужно знать о текущем видео и пользователе.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InteractionState {
    pub liked: bool,
    pub likes: i64,
    pub saved: bool,
    pub following: bool,
    pub comments: i64,
}

/// Комментарий вместе с именем автора.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentRow {
    pub author_name: String,
    pub body: String,
    pub created_at: i64,
    pub is_user: bool,
}

impl Db {
    /// Пользователь — единственный автор без ключа. Создаётся один раз.
    pub fn ensure_user(&self, name: &str, created_at: i64) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO authors(name, is_user, origin, created_at)
             SELECT ?1, 1, 'user', ?2
             WHERE NOT EXISTS (SELECT 1 FROM authors WHERE is_user = 1)",
            rusqlite::params![name, created_at],
        )?;
        self.conn
            .query_row(
                "SELECT id FROM authors WHERE is_user = 1 LIMIT 1",
                [],
                |row| row.get(0),
            )
            .map_err(DbError::from)
    }

    pub fn set_like(&self, video_id: i64, actor_id: i64, liked: bool) -> Result<()> {
        if liked {
            self.conn.execute(
                "INSERT OR IGNORE INTO likes(video_id, actor_id, created_at) VALUES (?1, ?2, ?3)",
                rusqlite::params![video_id, actor_id, now_unix()],
            )?;
        } else {
            self.conn.execute(
                "DELETE FROM likes WHERE video_id = ?1 AND actor_id = ?2",
                rusqlite::params![video_id, actor_id],
            )?;
        }
        Ok(())
    }

    pub fn set_saved(&self, video_id: i64, saved: bool) -> Result<()> {
        if saved {
            self.conn.execute(
                "INSERT INTO saved(video_id, at) VALUES (?1, ?2)
                 ON CONFLICT(video_id) DO NOTHING",
                rusqlite::params![video_id, now_unix()],
            )?;
        } else {
            self.conn
                .execute("DELETE FROM saved WHERE video_id = ?1", [video_id])?;
        }
        Ok(())
    }

    pub fn set_follow(&self, follower_id: i64, followee_id: i64, following: bool) -> Result<()> {
        if following {
            self.conn.execute(
                "INSERT OR IGNORE INTO follows(follower_id, followee_id, created_at)
                 VALUES (?1, ?2, ?3)",
                rusqlite::params![follower_id, followee_id, now_unix()],
            )?;
        } else {
            self.conn.execute(
                "DELETE FROM follows WHERE follower_id = ?1 AND followee_id = ?2",
                rusqlite::params![follower_id, followee_id],
            )?;
        }
        Ok(())
    }

    pub fn record_view(&self, video_id: i64, watched_ms: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO views(video_id, watched_ms, at) VALUES (?1, ?2, ?3)",
            rusqlite::params![video_id, watched_ms, now_unix()],
        )?;
        Ok(())
    }

    pub fn add_comment(&self, video_id: i64, author_id: i64, body: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO comments(video_id, author_id, body, created_at) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![video_id, author_id, body, now_unix()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn comments(&self, video_id: i64, limit: u32) -> Result<Vec<CommentRow>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT a.name, c.body, c.created_at, a.is_user
             FROM comments c JOIN authors a ON a.id = c.author_id
             WHERE c.video_id = ?1
             ORDER BY c.created_at DESC, c.id DESC
             LIMIT ?2",
        )?;
        let rows = statement.query_map(rusqlite::params![video_id, limit], |row| {
            Ok(CommentRow {
                author_name: row.get(0)?,
                body: row.get(1)?,
                created_at: row.get(2)?,
                is_user: row.get::<_, i64>(3)? == 1,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)
    }

    /// Лайки, избранное, подписка и число комментов одним запросом на каждую
    /// сущность — вызывается при смене видео, не каждый кадр.
    pub fn interaction_state(
        &self,
        video_id: i64,
        user_id: i64,
        author_id: i64,
    ) -> Result<InteractionState> {
        let (likes, liked): (i64, i64) = self.conn.query_row(
            "SELECT count(*), coalesce(sum(actor_id = ?2), 0) FROM likes WHERE video_id = ?1",
            rusqlite::params![video_id, user_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let saved: i64 = self.conn.query_row(
            "SELECT count(*) FROM saved WHERE video_id = ?1",
            [video_id],
            |row| row.get(0),
        )?;
        let following: i64 = self.conn.query_row(
            "SELECT count(*) FROM follows WHERE follower_id = ?1 AND followee_id = ?2",
            rusqlite::params![user_id, author_id],
            |row| row.get(0),
        )?;
        let comments: i64 = self.conn.query_row(
            "SELECT count(*) FROM comments WHERE video_id = ?1",
            [video_id],
            |row| row.get(0),
        )?;

        Ok(InteractionState {
            liked: liked > 0,
            likes,
            saved: saved > 0,
            following: following > 0,
            comments,
        })
    }
}

impl Db {
    /// Все материализованные авторы с ключами — вход для симуляции.
    pub fn authors_with_keys(&self) -> Result<Vec<(i64, String, String)>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT id, author_key, name FROM authors WHERE author_key IS NOT NULL",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)
    }

    pub fn video_id_by_key(&self, key_hex: &str) -> Result<Option<i64>> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT id FROM videos WHERE video_key = ?1")?;
        let mut rows = statement.query([key_hex])?;
        Ok(match rows.next()? {
            Some(row) => Some(row.get(0)?),
            None => None,
        })
    }

    /// Сколько лайков набрали все видео автора — его популярность.
    pub fn author_likes(&self, author_id: i64) -> Result<i64> {
        self.conn
            .query_row(
                "SELECT count(*) FROM likes l JOIN videos v ON v.id = l.video_id
                 WHERE v.author_id = ?1",
                [author_id],
                |row| row.get(0),
            )
            .map_err(DbError::from)
    }

    pub fn follow_count(&self) -> Result<i64> {
        self.conn
            .query_row("SELECT count(*) FROM follows", [], |row| row.get(0))
            .map_err(DbError::from)
    }

    pub fn video_count_for_author(&self, author_id: i64) -> Result<i64> {
        self.conn
            .query_row(
                "SELECT count(*) FROM videos WHERE author_id = ?1",
                [author_id],
                |row| row.get(0),
            )
            .map_err(DbError::from)
    }

    /// Расписание публикаций: id, ключ, имя, момент следующей публикации.
    pub fn author_schedules(&self) -> Result<Vec<(i64, String, String, i64)>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT id, author_key, name, next_publish_at FROM authors
             WHERE author_key IS NOT NULL ORDER BY id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)
    }

    pub fn set_next_publish(&self, author_id: i64, at: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE authors SET next_publish_at = ?2 WHERE id = ?1",
            rusqlite::params![author_id, at],
        )?;
        Ok(())
    }

    pub fn set_popularity(&self, author_id: i64, popularity: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE authors SET popularity = ?2 WHERE id = ?1",
            rusqlite::params![author_id, popularity],
        )?;
        Ok(())
    }
}

/// Карточка автора для экрана профиля.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorCard {
    pub id: i64,
    pub name: String,
    pub author_key: Option<String>,
    pub popularity: i64,
}

impl Db {
    pub fn author_card(&self, author_id: i64) -> Result<Option<AuthorCard>> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT id, name, author_key, popularity FROM authors WHERE id = ?1")?;
        let mut rows = statement.query([author_id])?;
        Ok(match rows.next()? {
            Some(row) => Some(AuthorCard {
                id: row.get(0)?,
                name: row.get(1)?,
                author_key: row.get(2)?,
                popularity: row.get(3)?,
            }),
            None => None,
        })
    }

    pub fn is_following(&self, follower_id: i64, followee_id: i64) -> Result<bool> {
        let count: i64 = self.conn.query_row(
            "SELECT count(*) FROM follows WHERE follower_id = ?1 AND followee_id = ?2",
            rusqlite::params![follower_id, followee_id],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    pub fn follower_count(&self, author_id: i64) -> Result<i64> {
        self.conn
            .query_row(
                "SELECT count(*) FROM follows WHERE followee_id = ?1",
                [author_id],
                |row| row.get(0),
            )
            .map_err(DbError::from)
    }

    pub fn following_count(&self, author_id: i64) -> Result<i64> {
        self.conn
            .query_row(
                "SELECT count(*) FROM follows WHERE follower_id = ?1",
                [author_id],
                |row| row.get(0),
            )
            .map_err(DbError::from)
    }

    fn video_rows(&self, sql: &str, params: impl rusqlite::Params) -> Result<Vec<VideoRow>> {
        let mut statement = self.conn.prepare_cached(sql)?;
        let rows = statement.query_map(params, |row| {
            Ok(VideoRow {
                id: row.get(0)?,
                author_id: row.get(1)?,
                video_key: row.get(2)?,
                theme: row.get(3)?,
                duration_ms: row.get(4)?,
                params_json: row.get(5)?,
                caption: row.get(6)?,
                created_at: row.get(7)?,
                sound_id: row.get(8)?,
                sound_recipe: row.get(9)?,
                sound_name: row.get(10)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)
    }

    pub fn author_videos(&self, author_id: i64, limit: u32) -> Result<Vec<VideoRow>> {
        self.video_rows(
            "SELECT v.id, v.author_id, v.video_key, v.theme, v.duration_ms, v.params, v.caption,
                    v.created_at, s.id, s.recipe, s.name
             FROM videos v LEFT JOIN sounds s ON s.id = v.sound_id
             WHERE v.author_id = ?1
             ORDER BY v.created_at DESC, v.id DESC LIMIT ?2",
            rusqlite::params![author_id, limit],
        )
    }

    pub fn saved_videos(&self, limit: u32) -> Result<Vec<VideoRow>> {
        self.video_rows(
            "SELECT v.id, v.author_id, v.video_key, v.theme, v.duration_ms, v.params, v.caption,
                    v.created_at, snd.id, snd.recipe, snd.name
             FROM saved s JOIN videos v ON v.id = s.video_id
             LEFT JOIN sounds snd ON snd.id = v.sound_id
             ORDER BY s.at DESC LIMIT ?1",
            [limit],
        )
    }

    pub fn liked_videos(&self, actor_id: i64, limit: u32) -> Result<Vec<VideoRow>> {
        self.video_rows(
            "SELECT v.id, v.author_id, v.video_key, v.theme, v.duration_ms, v.params, v.caption,
                    v.created_at, s.id, s.recipe, s.name
             FROM likes l JOIN videos v ON v.id = l.video_id
             LEFT JOIN sounds s ON s.id = v.sound_id
             WHERE l.actor_id = ?1
             ORDER BY l.created_at DESC LIMIT ?2",
            rusqlite::params![actor_id, limit],
        )
    }
}

/// Автор в результатах поиска.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorHit {
    pub id: i64,
    pub name: String,
    pub author_key: Option<String>,
    pub followers: i64,
}

impl Db {
    pub fn search_authors(&self, query: &str, limit: u32) -> Result<Vec<AuthorHit>> {
        let pattern = format!("%{}%", query.trim());
        let mut statement = self.conn.prepare_cached(
            "SELECT a.id, a.name, a.author_key,
                    (SELECT count(*) FROM follows f WHERE f.followee_id = a.id)
             FROM authors a
             WHERE a.is_user = 0 AND a.name LIKE ?1 COLLATE NOCASE
             ORDER BY (SELECT count(*) FROM follows f WHERE f.followee_id = a.id) DESC
             LIMIT ?2",
        )?;
        let rows = statement.query_map(rusqlite::params![pattern, limit], |row| {
            Ok(AuthorHit {
                id: row.get(0)?,
                name: row.get(1)?,
                author_key: row.get(2)?,
                followers: row.get(3)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)
    }

    pub fn search_videos(&self, query: &str, limit: u32) -> Result<Vec<VideoRow>> {
        let pattern = format!("%{}%", query.trim());
        self.video_rows(
            "SELECT v.id, v.author_id, v.video_key, v.theme, v.duration_ms, v.params, v.caption,
                    v.created_at, s.id, s.recipe, s.name
             FROM videos v LEFT JOIN sounds s ON s.id = v.sound_id
             WHERE v.caption LIKE ?1 COLLATE NOCASE
             ORDER BY v.created_at DESC LIMIT ?2",
            rusqlite::params![pattern, limit],
        )
    }
}

/// Событие для экрана «Входящие».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationKind {
    Like,
    Comment,
    Follow,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationRow {
    pub kind: NotificationKind,
    pub author_name: String,
    pub video_id: Option<i64>,
    pub body: Option<String>,
    pub at: i64,
}

impl Db {
    /// Уведомления пользователю: лайки и комменты на его видео плюс подписки
    /// на него. Отдельной таблицы нет — события выводятся из существующих.
    pub fn notifications(&self, user_id: i64, limit: u32) -> Result<Vec<NotificationRow>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT kind, author_name, video_id, body, at FROM (
                SELECT 'like' AS kind, a.name AS author_name, l.video_id AS video_id,
                       NULL AS body, l.created_at AS at
                FROM likes l
                JOIN videos v ON v.id = l.video_id
                JOIN authors a ON a.id = l.actor_id
                WHERE v.author_id = ?1 AND l.actor_id != ?1
                UNION ALL
                SELECT 'comment', a.name, c.video_id, c.body, c.created_at
                FROM comments c
                JOIN videos v ON v.id = c.video_id
                JOIN authors a ON a.id = c.author_id
                WHERE v.author_id = ?1 AND c.author_id != ?1
                UNION ALL
                SELECT 'follow', a.name, NULL, NULL, f.created_at
                FROM follows f
                JOIN authors a ON a.id = f.follower_id
                WHERE f.followee_id = ?1
             )
             ORDER BY at DESC
             LIMIT ?2",
        )?;
        let rows = statement.query_map(rusqlite::params![user_id, limit], |row| {
            let kind: String = row.get(0)?;
            Ok(NotificationRow {
                kind: match kind.as_str() {
                    "comment" => NotificationKind::Comment,
                    "follow" => NotificationKind::Follow,
                    _ => NotificationKind::Like,
                },
                author_name: row.get(1)?,
                video_id: row.get(2)?,
                body: row.get(3)?,
                at: row.get(4)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)
    }
}

impl Db {
    /// Создаёт звук по ключу, если его ещё нет, и возвращает id.
    pub fn ensure_sound(
        &self,
        author_id: i64,
        sound_key: &str,
        recipe_json: &str,
        name: &str,
        created_at: i64,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO sounds(sound_key, author_id, recipe, name, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(sound_key) DO NOTHING",
            rusqlite::params![sound_key, author_id, recipe_json, name, created_at],
        )?;
        self.conn
            .query_row(
                "SELECT id FROM sounds WHERE sound_key = ?1",
                [sound_key],
                |row| row.get(0),
            )
            .map_err(DbError::from)
    }

    pub fn attach_sound(&self, video_id: i64, sound_id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE videos SET sound_id = ?2 WHERE id = ?1",
            rusqlite::params![video_id, sound_id],
        )?;
        Ok(())
    }
}

/// Звук как сущность: имя, автор, рецепт и число видео.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundRow {
    pub id: i64,
    pub name: String,
    pub author_id: i64,
    pub author_name: String,
    pub recipe_json: String,
    pub videos: i64,
}

impl Db {
    pub fn sound_by_id(&self, sound_id: i64) -> Result<Option<SoundRow>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT s.id, s.name, s.author_id, a.name, s.recipe,
                    (SELECT count(*) FROM videos v WHERE v.sound_id = s.id)
             FROM sounds s JOIN authors a ON a.id = s.author_id
             WHERE s.id = ?1",
        )?;
        let mut rows = statement.query([sound_id])?;
        Ok(match rows.next()? {
            Some(row) => Some(SoundRow {
                id: row.get(0)?,
                name: row.get(1)?,
                author_id: row.get(2)?,
                author_name: row.get(3)?,
                recipe_json: row.get(4)?,
                videos: row.get(5)?,
            }),
            None => None,
        })
    }

    pub fn videos_by_sound(&self, sound_id: i64, limit: u32) -> Result<Vec<VideoRow>> {
        self.video_rows(
            "SELECT v.id, v.author_id, v.video_key, v.theme, v.duration_ms, v.params, v.caption,
                    v.created_at, s.id, s.recipe, s.name
             FROM videos v JOIN sounds s ON s.id = v.sound_id
             WHERE v.sound_id = ?1
             ORDER BY v.created_at DESC LIMIT ?2",
            rusqlite::params![sound_id, limit],
        )
    }

    pub fn videos_by_tag(&self, tag: &str, limit: u32) -> Result<Vec<VideoRow>> {
        let pattern = format!("%#{}%", tag.trim_start_matches('#'));
        self.video_rows(
            "SELECT v.id, v.author_id, v.video_key, v.theme, v.duration_ms, v.params, v.caption,
                    v.created_at, s.id, s.recipe, s.name
             FROM videos v LEFT JOIN sounds s ON s.id = v.sound_id
             WHERE v.caption LIKE ?1 COLLATE NOCASE
             ORDER BY v.created_at DESC LIMIT ?2",
            rusqlite::params![pattern, limit],
        )
    }

    pub fn sound_ids(&self, limit: u32) -> Result<Vec<i64>> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT id FROM sounds ORDER BY id LIMIT ?1")?;
        let rows = statement.query_map([limit], |row| row.get(0))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)
    }

    pub fn borrow_count(&self) -> Result<i64> {
        self.conn
            .query_row("SELECT count(*) FROM sound_borrows", [], |row| row.get(0))
            .map_err(DbError::from)
    }

    pub fn record_borrow(&self, video_id: i64, sound_id: i64) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO sound_borrows(video_id, sound_id) VALUES (?1, ?2)",
            rusqlite::params![video_id, sound_id],
        )?;
        Ok(())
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
    use westfolk_core::{LangPref, TastePoint};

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
            english_chance: 0.25,
            lang: LangPref::Ru,
            smoothness: 0.9,
            volume: 0.4,
        };
        let saved = db.save_settings(&wanted).expect("сохраняются");
        assert!((saved.english_chance - 0.25).abs() < 1e-6);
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

#[cfg(test)]
mod interaction_tests {
    use super::*;

    fn seeded(db: &Db) -> (i64, i64, i64) {
        let author = db
            .ensure_author("author-key", "ник", "feed", 0)
            .expect("автор");
        let video = db
            .ensure_video(&NewVideo {
                author_id: author,
                video_key: "video-key",
                period_index: 0,
                slot: 0,
                content_type: "video",
                theme: "noise",
                duration_ms: 15_000,
                params_json: "{}",
                caption: "подпись",
                source: "feed",
                created_at: 0,
            })
            .expect("видео");
        let user = db.ensure_user("я", 0).expect("пользователь");
        (video, author, user)
    }

    #[test]
    fn like_toggles_and_counts() {
        let db = Db::open_in_memory().expect("база");
        let (video, author, user) = seeded(&db);

        db.set_like(video, user, true).expect("лайк");
        let state = db
            .interaction_state(video, user, author)
            .expect("состояние");
        assert!(state.liked);
        assert_eq!(state.likes, 1);

        // Повторный лайк не должен удваивать счётчик.
        db.set_like(video, user, true).expect("повторный лайк");
        assert_eq!(db.interaction_state(video, user, author).unwrap().likes, 1);

        db.set_like(video, user, false).expect("снятие");
        let state = db
            .interaction_state(video, user, author)
            .expect("состояние");
        assert!(!state.liked);
        assert_eq!(state.likes, 0);
    }

    #[test]
    fn save_and_follow_toggle() {
        let db = Db::open_in_memory().expect("база");
        let (video, author, user) = seeded(&db);

        db.set_saved(video, true).expect("избранное");
        db.set_follow(user, author, true).expect("подписка");
        let state = db
            .interaction_state(video, user, author)
            .expect("состояние");
        assert!(state.saved);
        assert!(state.following);

        db.set_saved(video, false).expect("снятие избранного");
        db.set_follow(user, author, false).expect("отписка");
        let state = db
            .interaction_state(video, user, author)
            .expect("состояние");
        assert!(!state.saved);
        assert!(!state.following);
    }

    #[test]
    fn comments_are_counted_and_marked_as_user() {
        let db = Db::open_in_memory().expect("база");
        let (video, author, user) = seeded(&db);

        db.add_comment(video, user, "привет").expect("коммент");
        db.add_comment(video, author, "и тебе")
            .expect("коммент автора");

        let state = db
            .interaction_state(video, user, author)
            .expect("состояние");
        assert_eq!(state.comments, 2);

        let rows = db.comments(video, 10).expect("комменты");
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().any(|row| row.is_user && row.body == "привет"));
        assert!(rows.iter().any(|row| !row.is_user && row.body == "и тебе"));
    }

    #[test]
    fn user_is_created_once() {
        let db = Db::open_in_memory().expect("база");
        let first = db.ensure_user("я", 0).expect("пользователь");
        let second = db.ensure_user("я", 0).expect("пользователь");
        assert_eq!(first, second);
        let count: i64 = db
            .conn
            .query_row(
                "SELECT count(*) FROM authors WHERE is_user = 1",
                [],
                |row| row.get(0),
            )
            .expect("счётчик");
        assert_eq!(count, 1);
    }
}

#[cfg(test)]
mod profile_tests {
    use super::*;

    fn seeded(db: &Db) -> (i64, i64, i64, i64) {
        let author = db
            .ensure_author("profile-key", "ник", "feed", 0)
            .expect("автор");
        let second = db
            .ensure_author("profile-key-2", "второй", "feed", 0)
            .expect("автор");
        let user = db.ensure_user("я", 0).expect("пользователь");
        let mut first_video = 0;
        for (slot, author_id) in [(0, author), (1, author)] {
            let key = format!("video-{slot}");
            let video = db
                .ensure_video(&NewVideo {
                    author_id,
                    video_key: &key,
                    period_index: 0,
                    slot,
                    content_type: "video",
                    theme: "noise",
                    duration_ms: 20_000,
                    params_json: "{}",
                    caption: "подпись",
                    source: "test",
                    created_at: i64::from(slot),
                })
                .expect("видео");
            if slot == 0 {
                first_video = video;
            }
        }
        (author, second, user, first_video)
    }

    #[test]
    fn profile_card_and_counts() {
        let db = Db::open_in_memory().expect("база");
        let (author, second, user, _) = seeded(&db);

        db.set_follow(user, author, true).expect("подписка");
        db.set_follow(second, author, true).expect("подписка");

        let card = db
            .author_card(author)
            .expect("карточка")
            .expect("автор есть");
        assert_eq!(card.name, "ник");
        assert_eq!(card.author_key.as_deref(), Some("profile-key"));
        assert_eq!(db.follower_count(author).expect("подписчики"), 2);
        assert_eq!(db.following_count(user).expect("подписки"), 1);
        assert!(db.is_following(user, author).expect("проверка"));
        assert!(!db.is_following(author, user).expect("проверка"));
    }

    #[test]
    fn author_and_saved_videos() {
        let db = Db::open_in_memory().expect("база");
        let (author, _, user, video) = seeded(&db);

        let videos = db.author_videos(author, 10).expect("видео автора");
        assert_eq!(videos.len(), 2);

        db.set_saved(video, true).expect("избранное");
        let saved = db.saved_videos(10).expect("избранное");
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].id, video);

        db.set_like(video, user, true).expect("лайк");
        let liked = db.liked_videos(user, 10).expect("лайки");
        assert_eq!(liked.len(), 1);
    }
}

#[cfg(test)]
mod search_tests {
    use super::*;

    #[test]
    fn search_finds_authors_by_substring_and_skips_user() {
        let db = Db::open_in_memory().expect("база");
        let author = db
            .ensure_author("search-key", "абв_где", "feed", 0)
            .expect("автор");
        db.ensure_user("я", 0).expect("пользователь");

        let hits = db.search_authors("абв", 10).expect("поиск");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, author);

        let by_user = db.search_authors("я", 10).expect("поиск");
        assert!(
            by_user.iter().all(|hit| hit.name != "я"),
            "пользователь не должен попадать в поиск авторов"
        );
        assert!(
            db.search_authors("неттакого", 10)
                .expect("поиск")
                .is_empty()
        );
    }

    #[test]
    fn search_finds_videos_by_caption() {
        let db = Db::open_in_memory().expect("база");
        let author = db.ensure_author("k", "ник", "feed", 0).expect("автор");
        for (key, caption) in [("v1", "#тег раз"), ("v2", "без метки")] {
            db.ensure_video(&NewVideo {
                author_id: author,
                video_key: key,
                period_index: 0,
                slot: 0,
                content_type: "video",
                theme: "noise",
                duration_ms: 15_000,
                params_json: "{}",
                caption,
                source: "test",
                created_at: 0,
            })
            .expect("видео");
        }

        let hits = db.search_videos("тег", 10).expect("поиск");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].caption, "#тег раз");
    }
}

#[cfg(test)]
mod inbox_tests {
    use super::*;

    #[test]
    fn notifications_cover_likes_comments_and_follows() {
        let db = Db::open_in_memory().expect("база");
        let user = db.ensure_user("я", 0).expect("пользователь");
        let author = db
            .ensure_author("inbox-key", "ник", "feed", 0)
            .expect("автор");

        let video = db
            .ensure_video(&NewVideo {
                author_id: user,
                video_key: "user-video",
                period_index: 0,
                slot: 0,
                content_type: "video",
                theme: "noise",
                duration_ms: 15_000,
                params_json: "{}",
                caption: "моё",
                source: "user",
                created_at: 10,
            })
            .expect("видео");

        db.set_like(video, author, true).expect("лайк");
        db.add_comment(video, author, "круто").expect("коммент");
        db.set_follow(author, user, true).expect("подписка");
        // Свой лайк не должен попадать во входящие.
        db.set_like(video, user, true).expect("свой лайк");

        let rows = db.notifications(user, 50).expect("входящие");
        assert_eq!(rows.len(), 3, "ожидались лайк, коммент и подписка");
        assert!(rows.iter().any(|row| row.kind == NotificationKind::Like));
        assert!(rows.iter().any(|row| row.kind == NotificationKind::Comment));
        assert!(rows.iter().any(|row| row.kind == NotificationKind::Follow));
        assert!(rows.iter().all(|row| row.author_name == "ник"));
        assert!(
            rows.iter().any(|row| row.body.as_deref() == Some("круто")),
            "текст коммента не попал во входящие"
        );
    }
}

#[cfg(test)]
mod sound_tests {
    use super::*;

    #[test]
    fn sound_is_attached_and_returned_with_video() {
        let db = Db::open_in_memory().expect("база");
        let author = db
            .ensure_author("sound-key", "ник", "feed", 0)
            .expect("автор");
        let video = db
            .ensure_video(&NewVideo {
                author_id: author,
                video_key: "sound-video",
                period_index: 0,
                slot: 0,
                content_type: "video",
                theme: "noise",
                duration_ms: 15_000,
                params_json: "{}",
                caption: "подпись",
                source: "user",
                created_at: 0,
            })
            .expect("видео");

        let recipe = r#"{"root_hz":110.0,"scale":1,"tempo_bpm":120.0,"waveform":2,"brightness":0.5,"noise":0.2,"pad":0.3,"arp":1}"#;
        let sound = db
            .ensure_sound(author, "sound-entity", recipe, "имя звука", 0)
            .expect("звук");
        db.attach_sound(video, sound).expect("прикрепление");

        let rows = db.feed_videos(10).expect("видео");
        let row = &rows[0].0;
        assert_eq!(row.sound_recipe.as_deref(), Some(recipe));
        assert_eq!(row.sound_name.as_deref(), Some("имя звука"));
    }

    #[test]
    fn sound_page_and_tag_queries() {
        let db = Db::open_in_memory().expect("база");
        let author = db
            .ensure_author("page-key", "ник", "feed", 0)
            .expect("автор");
        let video = db
            .ensure_video(&NewVideo {
                author_id: author,
                video_key: "page-video",
                period_index: 0,
                slot: 0,
                content_type: "video",
                theme: "noise",
                duration_ms: 15_000,
                params_json: "{}",
                caption: "#тег подпись",
                source: "feed",
                created_at: 0,
            })
            .expect("видео");
        let sound = db
            .ensure_sound(author, "page-sound", "{}", "звук", 0)
            .expect("звук");
        db.attach_sound(video, sound).expect("прикрепление");
        db.record_borrow(video, sound).expect("заимствование");

        let card = db.sound_by_id(sound).expect("звук").expect("есть");
        assert_eq!(card.name, "звук");
        assert_eq!(card.author_name, "ник");
        assert_eq!(card.videos, 1);

        assert_eq!(db.videos_by_sound(sound, 10).expect("видео").len(), 1);
        assert_eq!(db.videos_by_tag("тег", 10).expect("хештег").len(), 1);
        assert_eq!(db.borrow_count().expect("заимствования"), 1);
    }
}
