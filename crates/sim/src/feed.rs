//! Материализация мира и выборка ленты.
//!
//! Неизвестный автор существует как ключ; как только его видео нужно показать,
//! он и его видео записываются в базу и дальше не меняются. Порядок ленты
//! учитывает квадрат вкуса из настроек.

use westfolk_core::text;
use westfolk_core::{
    Composition, Key, Rng, Settings, SoundRecipe, Theme, VideoParams, WorldSeed, author_key,
    child_key, video_key,
};
use westfolk_db::{Db, DbError, NewVideo};

/// Сколько авторов создаётся при первом запуске.
pub const BOOTSTRAP_AUTHORS: u64 = 12;
/// Сколько видео у автора при первом запуске.
pub const BOOTSTRAP_VIDEOS: u32 = 5;

/// Видео, готовое к показу в ленте.
#[derive(Clone, Debug)]
pub struct FeedEntry {
    pub video_id: i64,
    pub author_id: i64,
    pub author_name: String,
    pub author_key: String,
    pub composition: Composition,
    pub caption: String,
    /// Звук видео: свой сохранённый или выведенный из ключа.
    pub sound_id: Option<i64>,
    pub sound_recipe: SoundRecipe,
    pub sound_name: String,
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
    let mut authors: Vec<(Key, i64)> = Vec::with_capacity(BOOTSTRAP_AUTHORS as usize);
    for ticket in 0..BOOTSTRAP_AUTHORS {
        let author = author_key(seed, ticket);
        let name = text::author_name(&author, settings.english_chance);
        let author_id = db.ensure_author(&author.to_hex(), &name, "feed", now)?;
        authors.push((author, author_id));
    }

    for (ticket, (author, author_id)) in authors.iter().enumerate() {
        for slot in 0..BOOTSTRAP_VIDEOS {
            let key = video_key(author, 0, slot);
            let params = VideoParams::from_key(&key);
            let caption = text::caption(&key, settings.english_chance);
            let params_json = serde_json::to_string(&params)?;
            let created_at = now - (ticket as i64 * 137 + slot as i64 * 41);

            let video_id = db.ensure_video(&NewVideo {
                author_id: *author_id,
                video_key: &key.to_hex(),
                period_index: 0,
                slot,
                content_type: params.content_type.as_str(),
                theme: params.theme.as_str(),
                duration_ms: params.duration_ms,
                params_json: &params_json,
                caption: &caption,
                source: "feed",
                created_at,
            })?;
            publish_sound(db, *author_id, &key, video_id, settings, created_at)?;
            seed_engagement(db, &key, video_id, &authors, settings)?;
        }
    }
    Ok(())
}

/// Сохраняет звук видео и иногда заимствует чужой: заимствующий получает
/// ссылку на автора оригинала через `sound_borrows`.
pub(crate) fn publish_sound(
    db: &Db,
    author_id: i64,
    video_key: &Key,
    video_id: i64,
    settings: &Settings,
    created_at: i64,
) -> Result<(), DbError> {
    let sound_key = child_key(video_key, b"sound");
    let recipe = SoundRecipe::from_key(&sound_key);
    let recipe_json = serde_json::to_string(&recipe)?;
    let name = text::sound_name(&sound_key, settings.english_chance);
    let own = db.ensure_sound(
        author_id,
        &sound_key.to_hex(),
        &recipe_json,
        &name,
        created_at,
    )?;
    db.attach_sound(video_id, own)?;

    let borrow_seed = child_key(video_key, b"borrow");
    let mut rng = Rng::from_key(&borrow_seed);
    if rng.f32() < 0.3 {
        let ids = db.sound_ids(500)?;
        if !ids.is_empty() {
            let pick = ids[(rng.next_u64() as usize) % ids.len()];
            if pick != own {
                db.attach_sound(video_id, pick)?;
                db.record_borrow(video_id, pick)?;
            }
        }
    }
    Ok(())
}

/// Реакции авторов на видео пользователя: тот же стартовый набор, что у
/// остальных видео, но вызывается из приложения после публикации.
pub fn engage(db: &Db, settings: &Settings, video_id: i64, video_key: &Key) -> Result<(), DbError> {
    let authors = db.authors_with_keys()?;
    let pairs: Vec<(Key, i64)> = authors
        .iter()
        .filter_map(|(id, hex, _)| Key::from_hex(hex).ok().map(|key| (key, *id)))
        .collect();
    seed_engagement(db, video_key, video_id, &pairs, settings)
}

/// Начальные лайки и комменты авторов. Идемпотентно: если у видео уже есть
/// комменты, повторно не заполняем. Фаза симуляции заменит это живыми
/// событиями, но стартовое состояние нужно уже сейчас, иначе счётчики пусты.
pub(crate) fn seed_engagement(
    db: &Db,
    video_key: &Key,
    video_id: i64,
    authors: &[(Key, i64)],
    settings: &Settings,
) -> Result<(), DbError> {
    if !authors.is_empty() {
        let mut rng = Rng::from_key(video_key);
        let likes = 2 + (rng.next_u64() % 9) as usize;
        for _ in 0..likes {
            let (_, author_id) = authors[(rng.next_u64() as usize) % authors.len()];
            db.set_like(video_id, author_id, true)?;
        }
    }

    let already_commented = !db.comments(video_id, 1)?.is_empty();
    if already_commented || authors.is_empty() {
        return Ok(());
    }

    let mut rng = Rng::from_key(video_key);
    let comments = (rng.next_u64() % 4) as u32;
    for index in 0..comments {
        let (_, author_id) = authors[(rng.next_u64() as usize) % authors.len()];
        let tag = format!("comment:{index}");
        let body = text::caption(
            &child_key(video_key, tag.as_bytes()),
            settings.english_chance,
        );
        db.add_comment(video_id, author_id, &body)?;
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
            let composition = Composition::parse(&video.params_json)?;
            let base = taste_weight(settings, composition.theme()).max(0.02);
            let score = base * (0.6 + jitter(&video.video_key) * 0.8);
            let derived = child_key(&Key::from_hex(&video.video_key).ok()?, b"sound");
            let (sound_recipe, sound_name) = match (&video.sound_recipe, &video.sound_name) {
                (Some(json), Some(name)) => (
                    serde_json::from_str::<SoundRecipe>(json)
                        .unwrap_or_else(|_| SoundRecipe::from_key(&derived)),
                    name.clone(),
                ),
                _ => (
                    SoundRecipe::from_key(&derived),
                    text::sound_name(&derived, settings.english_chance),
                ),
            };
            Some((
                score,
                FeedEntry {
                    video_id: video.id,
                    author_id: video.author_id,
                    author_name: author.name,
                    author_key: author.author_key.unwrap_or_default(),
                    composition,
                    caption: video.caption,
                    sound_id: video.sound_id,
                    sound_recipe,
                    sound_name,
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
            assert!((15_000..=180_000).contains(&entry.composition.duration_ms()));
        }
    }

    #[test]
    fn engagement_is_seeded_once() {
        let db = test_db();
        let seed = WorldSeed::from_phrase("реакции");
        let settings = Settings::default();
        materialize(&db, &seed, &settings).expect("мир создаётся");

        let (video, _) = db.feed_videos(1).expect("видео").remove(0);
        let likes = db
            .interaction_state(video.id, 0, 0)
            .expect("состояние")
            .likes;
        let comments = db.comments(video.id, 100).expect("комменты").len();
        assert!(likes >= 2, "ожидались стартовые лайки, получено {likes}");

        materialize(&db, &seed, &settings).expect("повторная материализация");
        assert_eq!(
            db.interaction_state(video.id, 0, 0).unwrap().likes,
            likes,
            "лайки продублировались"
        );
        assert_eq!(
            db.comments(video.id, 100).unwrap().len(),
            comments,
            "комменты продублировались"
        );
    }

    #[test]
    fn every_video_gets_a_sound_and_some_borrow() {
        let db = test_db();
        let seed = WorldSeed::from_phrase("звуки");
        let settings = Settings::default();
        materialize(&db, &seed, &settings).expect("мир");

        let videos = db.feed_videos(500).expect("видео");
        assert!(
            videos.iter().all(|(video, _)| video.sound_id.is_some()),
            "у каждого видео должен быть звук"
        );
        assert!(
            db.borrow_count().expect("заимствования") > 0,
            "авторы ни разу не заимствовали звук"
        );
    }

    #[test]
    fn stored_sound_wins_over_derived() {
        let db = test_db();
        let seed = WorldSeed::from_phrase("звук редактора");
        let settings = Settings::default();
        materialize(&db, &seed, &settings).expect("мир");
        let (video, author) = db.feed_videos(1).expect("видео").remove(0);

        let mut recipe = SoundRecipe::from_key(&seed.key());
        recipe.tempo_bpm = 77.0;
        let json = serde_json::to_string(&recipe).expect("json");
        let sound_id = db
            .ensure_sound(author.id, "editor-sound", &json, "мой звук", 0)
            .expect("звук");
        db.attach_sound(video.id, sound_id).expect("прикрепление");

        let entries = feed(&db, &settings, 500).expect("лента");
        let entry = entries
            .iter()
            .find(|entry| entry.video_id == video.id)
            .expect("видео в ленте");
        assert!((entry.sound_recipe.tempo_bpm - 77.0).abs() < 1e-3);
        assert_eq!(entry.sound_name, "мой звук");
    }

    #[test]
    fn user_video_lands_in_feed_with_reactions() {
        let db = test_db();
        let seed = WorldSeed::from_phrase("редактор");
        let settings = Settings::default();
        materialize(&db, &seed, &settings).expect("мир");
        let user = db.ensure_user("я", 0).expect("пользователь");

        let key = WorldSeed::random().key();
        let params = VideoParams::from_key(&key);
        let params_json = serde_json::to_string(&params).expect("json");
        let video_id = db
            .ensure_video(&NewVideo {
                author_id: user,
                video_key: &key.to_hex(),
                period_index: 0,
                slot: 0,
                content_type: params.content_type.as_str(),
                theme: params.theme.as_str(),
                duration_ms: params.duration_ms,
                params_json: &params_json,
                caption: "моё видео",
                source: "user",
                created_at: 1,
            })
            .expect("видео");
        engage(&db, &settings, video_id, &key).expect("реакции");

        let entries = feed(&db, &settings, 500).expect("лента");
        assert!(
            entries.iter().any(|entry| entry.video_id == video_id),
            "видео пользователя не попало в ленту"
        );
        let likes = db
            .interaction_state(video_id, user, user)
            .expect("состояние")
            .likes;
        assert!(likes >= 2, "авторы не отреагировали: {likes} лайков");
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
            top.composition.theme(),
            Theme::Fractals,
            "в углу фракталов первым должен идти фрактал"
        );
    }
}
