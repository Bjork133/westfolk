//! Материализация мира и выборка ленты.
//!
//! Неизвестный автор существует как ключ; как только его видео нужно показать,
//! он и его видео записываются в базу и дальше не меняются. Порядок ленты
//! учитывает квадрат вкуса из настроек.

use westfolk_core::text;
use westfolk_core::{ContentType, Settings, Theme, VideoParams, WorldSeed, author_key, video_key};
use westfolk_db::{Db, DbError, NewVideo};

/// Сколько авторов создаётся при первом запуске.
pub const BOOTSTRAP_AUTHORS: u64 = 12;
/// Сколько видео у автора при первом запуске.
pub const BOOTSTRAP_VIDEOS: u32 = 5;

/// Видео, готовое к показу в ленте.
#[derive(Clone, Debug)]
pub struct FeedEntry {
    pub video_id: i64,
    pub author_name: String,
    pub author_key: String,
    pub params: VideoParams,
    pub caption: String,
}

fn content_type_name(content_type: ContentType) -> &'static str {
    match content_type {
        ContentType::Photo => "photo",
        ContentType::Video => "video",
        ContentType::Collage => "collage",
    }
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

/// Создаёт авторов и их видео, если их ещё нет. Повторный вызов ничего не дублирует.
pub fn materialize(db: &Db, seed: &WorldSeed, settings: &Settings) -> Result<(), DbError> {
    let now = now_unix();
    for ticket in 0..BOOTSTRAP_AUTHORS {
        let author = author_key(seed, ticket);
        let name = text::author_name(&author, settings.alphabets);
        let author_id = db.ensure_author(&author.to_hex(), &name, "feed", now)?;

        for slot in 0..BOOTSTRAP_VIDEOS {
            let key = video_key(&author, 0, slot);
            let params = VideoParams::from_key(&key);
            let caption = text::caption(&key, settings.alphabets);
            let params_json = serde_json::to_string(&params)?;
            let created_at = now - (ticket as i64 * 137 + slot as i64 * 41);

            db.ensure_video(&NewVideo {
                author_id,
                video_key: &key.to_hex(),
                period_index: 0,
                slot,
                content_type: content_type_name(params.content_type),
                theme: params.theme.as_str(),
                duration_ms: params.duration_ms,
                params_json: &params_json,
                caption: &caption,
                source: "feed",
                created_at,
            })?;
        }
    }
    Ok(())
}

fn taste_weight(settings: &Settings, theme: Theme) -> f32 {
    settings
        .taste
        .weights()
        .into_iter()
        .find(|(candidate, _)| *candidate == theme)
        .map(|(_, weight)| weight)
        .unwrap_or(0.25)
}

/// Стабильный разброс от строки ключа: нужен, чтобы одинаковые веса не
/// выстраивались в один и тот же порядок.
fn jitter(text: &str) -> f32 {
    let mut hash = 2_166_136_261u32;
    for byte in text.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    (hash % 1000) as f32 / 1000.0
}

/// Лента по вкусу: темы, на которые наведён квадрат, идут выше.
pub fn feed(db: &Db, settings: &Settings, limit: u32) -> Result<Vec<FeedEntry>, DbError> {
    let rows = db.feed_videos(limit)?;
    let mut scored: Vec<(f32, FeedEntry)> = rows
        .into_iter()
        .filter_map(|(video, author)| {
            let params: VideoParams = serde_json::from_str(&video.params_json).ok()?;
            let base = taste_weight(settings, params.theme).max(0.02);
            let score = base * (0.6 + jitter(&video.video_key) * 0.8);
            Some((
                score,
                FeedEntry {
                    video_id: video.id,
                    author_name: author.name,
                    author_key: author.author_key.unwrap_or_default(),
                    params,
                    caption: video.caption,
                },
            ))
        })
        .collect();

    scored.sort_by(|left, right| right.0.total_cmp(&left.0));
    Ok(scored.into_iter().map(|(_, entry)| entry).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> Db {
        Db::open_in_memory().expect("база открывается")
    }

    #[test]
    fn materialize_is_idempotent() {
        let db = test_db();
        let seed = WorldSeed::from_phrase("лента");
        let settings = Settings::default();

        materialize(&db, &seed, &settings).expect("мир создаётся");
        let first = db.feed_videos(500).expect("видео читаются").len();
        materialize(&db, &seed, &settings).expect("мир создаётся повторно");
        let second = db.feed_videos(500).expect("видео читаются").len();

        assert_eq!(first, second, "повторная материализация дублирует видео");
        assert_eq!(
            first,
            (BOOTSTRAP_AUTHORS * u64::from(BOOTSTRAP_VIDEOS)) as usize
        );
    }

    #[test]
    fn feed_parses_and_carries_text() {
        let db = test_db();
        let seed = WorldSeed::from_phrase("лента");
        let settings = Settings::default();
        materialize(&db, &seed, &settings).expect("мир создаётся");

        let entries = feed(&db, &settings, 60).expect("лента собирается");
        assert_eq!(entries.len(), 60);
        for entry in &entries {
            assert!(!entry.author_name.is_empty());
            assert!(!entry.caption.is_empty(), "подпись не должна быть пустой");
            assert!((15_000..=180_000).contains(&entry.params.duration_ms));
        }
    }

    #[test]
    fn taste_pulls_its_theme_to_the_top() {
        let db = test_db();
        let seed = WorldSeed::from_phrase("вкус");
        let settings = Settings {
            taste: westfolk_core::TastePoint { x: 1.0, y: 0.0 },
            ..Settings::default()
        };
        materialize(&db, &seed, &settings).expect("мир создаётся");

        let entries = feed(&db, &settings, 60).expect("лента собирается");
        let top = entries.first().expect("лента не пустая");
        assert_eq!(
            top.params.theme,
            Theme::Fractals,
            "в углу фракталов первым должен идти фрактал"
        );
    }
}
