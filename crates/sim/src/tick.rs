//! Тик симуляции: публикации по расписанию, популярность и подписки.
//!
//! У каждого автора в базе хранится момент следующей публикации, поэтому
//! догон мира не зависит от того, сколько раз приложение запускали, и не
//! плодит дубли при скачках популярности.

use westfolk_core::{Key, Rng, Settings, VideoParams, child_key, text, video_key};
use westfolk_db::{Db, DbError, NewVideo};

use crate::feed::{publish_sound, seed_engagement};

/// Сколько публикаций догоняем за один тик: защита от мира, прожитого год.
const MAX_CATCHUP_PERIODS: u32 = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TickReport {
    pub new_videos: usize,
}

fn draw_key(actor: &Key, target: &Key) -> [u8; 8] {
    let key = child_key(actor, target.as_bytes());
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&key.as_bytes()[..8]);
    bytes
}

/// Интервал между публикациями: популярные публикуются до двух раз чаще.
fn effective_period(base_period: f32, likes: i64) -> f32 {
    let boost = 1.0 + (likes as f32 / 60.0).min(1.0);
    (base_period / boost).max(60.0)
}

/// Продвигает мир до момента `now` (unix-секунды).
pub fn tick(db: &Db, settings: &Settings, epoch: i64, now: i64) -> Result<TickReport, DbError> {
    let schedules = db.author_schedules()?;
    if schedules.is_empty() {
        return Ok(TickReport::default());
    }

    let base_period = settings.key_period_secs.max(60) as f32;
    let mut keys: Vec<(i64, Key)> = Vec::new();
    let mut popularity: Vec<(i64, i64)> = Vec::new();
    let mut new_videos = 0;

    for (author_id, key_hex, _name, next_publish_at) in &schedules {
        let Ok(author_key) = Key::from_hex(key_hex) else {
            continue;
        };
        keys.push((*author_id, author_key));

        let likes = db.author_likes(*author_id)?;
        db.set_popularity(*author_id, likes)?;
        popularity.push((*author_id, likes));

        let mut next = if *next_publish_at > 0 {
            *next_publish_at
        } else {
            epoch + effective_period(base_period, likes) as i64
        };
        let mut published = 0;

        while next <= now && published < MAX_CATCHUP_PERIODS {
            let key = video_key(&author_key, next as u64, 0);
            let key_hex = key.to_hex();

            if db.video_id_by_key(&key_hex)?.is_none() {
                let params = VideoParams::from_key(&key);
                let caption = text::caption(&key, settings.english_chance);
                let params_json = serde_json::to_string(&params)?;

                let video_id = db.ensure_video(&NewVideo {
                    author_id: *author_id,
                    video_key: &key_hex,
                    period_index: next as u64,
                    slot: 0,
                    content_type: params.content_type.as_str(),
                    theme: params.theme.as_str(),
                    duration_ms: params.duration_ms,
                    params_json: &params_json,
                    caption: &caption,
                    source: "tick",
                    created_at: next,
                })?;

                publish_sound(db, *author_id, &key, video_id, settings, next)?;
                let author_pairs: Vec<(Key, i64)> =
                    keys.iter().map(|(id, key)| (*key, *id)).collect();
                seed_engagement(db, &key, video_id, &author_pairs, settings)?;
                new_videos += 1;
            }

            next += effective_period(base_period, likes) as i64;
            published += 1;
        }

        db.set_next_publish(*author_id, next)?;
    }

    // Подписки: чем популярнее цель, тем выше шанс, что на неё подпишутся.
    let popularity_of = |author_id: i64| -> f32 {
        popularity
            .iter()
            .find(|(id, _)| *id == author_id)
            .map(|(_, likes)| *likes as f32)
            .unwrap_or(0.0)
    };

    for (follower_id, follower_key) in &keys {
        for (target_id, target_key) in &keys {
            if follower_id == target_id {
                continue;
            }
            let mut rng = Rng::from_bytes(draw_key(follower_key, target_key));
            let chance = 0.02 + 0.4 * (popularity_of(*target_id) / 50.0).min(1.0);
            if rng.f32() < chance {
                db.set_follow(*follower_id, *target_id, true)?;
            }
        }
    }

    Ok(TickReport { new_videos })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed::materialize;
    use westfolk_core::{Settings, WorldSeed, author_key};

    fn world() -> (Db, Settings) {
        let db = Db::open_in_memory().expect("база");
        let seed = WorldSeed::from_phrase("симуляция");
        let settings = Settings::default();
        materialize(&db, &seed, &settings).expect("мир");
        (db, settings)
    }

    #[test]
    fn tick_publishes_new_videos_once() {
        let (db, settings) = world();
        let epoch = 1_700_000_000;
        let before = db.feed_videos(10_000).expect("видео").len();

        let report = tick(&db, &settings, epoch, epoch + 12 * 3600).expect("тик");
        assert!(report.new_videos >= 12, "ожидались новые видео: {report:?}");

        let after = db.feed_videos(10_000).expect("видео").len();
        assert_eq!(after, before + report.new_videos);

        let again = tick(&db, &settings, epoch, epoch + 12 * 3600).expect("повторный тик");
        assert_eq!(again.new_videos, 0, "повторный тик создал дубли");
    }

    #[test]
    fn schedule_moves_into_the_future() {
        let (db, settings) = world();
        let epoch = 1_700_000_000;
        let now = epoch + 24 * 3600;
        tick(&db, &settings, epoch, now).expect("тик");

        let schedules = db.author_schedules().expect("расписание");
        assert!(!schedules.is_empty());
        for (_, _, _, next) in schedules {
            assert!(
                next > now,
                "следующая публикация должна быть в будущем: {next}"
            );
        }
    }

    #[test]
    fn follows_appear_between_authors() {
        let (db, settings) = world();
        let epoch = 1_700_000_000;
        tick(&db, &settings, epoch, epoch + 24 * 3600).expect("тик");
        assert!(
            db.follow_count().expect("подписки") > 0,
            "подписки между авторами не появились"
        );
    }

    #[test]
    fn popular_author_publishes_more_often() {
        let db = Db::open_in_memory().expect("база");
        let seed = WorldSeed::from_phrase("каденс");
        let settings = Settings::default();
        let epoch = 1_700_000_000;

        let popular_key = author_key(&seed, 0);
        let calm_key = author_key(&seed, 1);
        let popular_id = db
            .ensure_author(&popular_key.to_hex(), "популярный", "test", 0)
            .expect("автор");
        let calm_id = db
            .ensure_author(&calm_key.to_hex(), "спокойный", "test", 0)
            .expect("автор");

        let mut popular_video = 0;
        for (author_id, key) in [(popular_id, &popular_key), (calm_id, &calm_key)] {
            let video_key_hex = video_key(key, 0, 0).to_hex();
            let params = VideoParams::from_key(&video_key(key, 0, 0));
            let params_json = serde_json::to_string(&params).expect("json");
            let video_id = db
                .ensure_video(&NewVideo {
                    author_id,
                    video_key: &video_key_hex,
                    period_index: 0,
                    slot: 0,
                    content_type: "video",
                    theme: params.theme.as_str(),
                    duration_ms: params.duration_ms,
                    params_json: &params_json,
                    caption: "подпись",
                    source: "test",
                    created_at: 0,
                })
                .expect("видео");
            if author_id == popular_id {
                popular_video = video_id;
            }
        }

        for ticket in 0..60u64 {
            let actor = author_key(&WorldSeed::from_phrase("фанаты"), ticket);
            let actor_id = db
                .ensure_author(&actor.to_hex(), "фанат", "test", 0)
                .expect("фанат");
            db.set_like(popular_video, actor_id, true).expect("лайк");
        }

        tick(&db, &settings, epoch, epoch + 12 * 3600).expect("тик");

        let popular = db.video_count_for_author(popular_id).expect("счётчик");
        let calm = db.video_count_for_author(calm_id).expect("счётчик");
        assert!(
            popular > calm,
            "популярный должен публиковаться чаще: {popular} против {calm}"
        );
    }
}
