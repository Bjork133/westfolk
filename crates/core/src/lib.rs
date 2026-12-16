//! Ключи и детерминизм мира westfolk.
//!
//! Весь мир выводится из одного зерна: `WorldSeed` → `author_key` → `video_key` /
//! `sound_key`. Никаких случайных источников в рантайме — только чистые функции
//! от ключа, чтобы один и тот же мир воспроизводился на любой машине.

pub mod composition;
pub mod content;
mod key;
pub mod settings;
pub mod sound;
pub mod text;

pub use composition::{Composition, Layer, MAX_LAYERS};
pub use content::Rng;
pub use content::{ContentType, NoiseParams, Palette, VideoParams};
pub use key::{Key, KeyError};
pub use settings::{LangPref, Settings, TastePoint, Theme};
pub use sound::SoundRecipe;

use blake3::Hasher;

const PHRASE_CONTEXT: &str = "westfolk.world.phrase.v1";
const AUTHOR_CONTEXT: &str = "westfolk.world.author.v1";
const VIDEO_CONTEXT: &str = "westfolk.world.video.v1";
const SOUND_CONTEXT: &str = "westfolk.world.sound.v1";
const CHILD_CONTEXT: &str = "westfolk.world.child.v1";

/// Зерно мира: его можно показать строкой, сохранить и перенести на другую машину.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorldSeed(Key);

impl WorldSeed {
    /// Новое зерно из системного источника случайности. Вызывается один раз при
    /// первом запуске, дальше живёт в базе.
    pub fn random() -> Self {
        let mut bytes = [0u8; Key::LEN];
        getrandom::fill(&mut bytes).expect("системный генератор случайности недоступен");
        Self(Key::from_bytes(bytes))
    }

    /// Зерно из произвольной фразы — полезно для тестов и ручного ввода.
    pub fn from_phrase(phrase: &str) -> Self {
        let mut hasher = Hasher::new_derive_key(PHRASE_CONTEXT);
        hasher.update(phrase.as_bytes());
        Self(Key::from_bytes(*hasher.finalize().as_bytes()))
    }

    pub fn from_key(key: Key) -> Self {
        Self(key)
    }

    pub fn key(&self) -> Key {
        self.0
    }

    pub fn to_hex(self) -> String {
        self.0.to_hex()
    }

    pub fn from_hex(text: &str) -> Result<Self, KeyError> {
        Key::from_hex(text).map(Self)
    }
}

impl std::fmt::Display for WorldSeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl std::fmt::Debug for WorldSeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WorldSeed({}…)", &self.to_hex()[..8])
    }
}

fn derive(context: &str, parts: &[&[u8]]) -> Key {
    let mut hasher = Hasher::new_derive_key(context);
    for part in parts {
        hasher.update(part);
    }
    Key::from_bytes(*hasher.finalize().as_bytes())
}

/// Ключ автора: идентичность, из которой выводится всё остальное. Неизвестный
/// автор — это такой ключ, у которого ещё нет строки в базе.
pub fn author_key(seed: &WorldSeed, ticket: u64) -> Key {
    derive(AUTHOR_CONTEXT, &[seed.0.as_bytes(), &ticket.to_le_bytes()])
}

/// Ключ видео: авторский ключ плюс номер периода и слот внутри периода.
/// Именно он задаёт тему, длительность, палитру и всё содержимое.
pub fn video_key(author: &Key, period: u64, slot: u32) -> Key {
    derive(
        VIDEO_CONTEXT,
        &[
            author.as_bytes(),
            &period.to_le_bytes(),
            &slot.to_le_bytes(),
        ],
    )
}

/// Дочерний ключ: производная сущность внутри видео или автора (комментарий,
/// слой, вариант кадра). Домен отдельный, чтобы потомки не сталкивались с
/// ключами верхнего уровня.
pub fn child_key(key: &Key, tag: &[u8]) -> Key {
    let mut hasher = Hasher::new_derive_key(CHILD_CONTEXT);
    hasher.update(key.as_bytes());
    hasher.update(tag);
    Key::from_bytes(*hasher.finalize().as_bytes())
}

/// Ключ звука: отдельная доменная метка, чтобы звук не совпадал с видео.
pub fn sound_key(author: &Key, period: u64, slot: u32) -> Key {
    derive(
        SOUND_CONTEXT,
        &[
            author.as_bytes(),
            &period.to_le_bytes(),
            &slot.to_le_bytes(),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phrase_is_deterministic() {
        let a = WorldSeed::from_phrase("вавилон");
        let b = WorldSeed::from_phrase("вавилон");
        assert_eq!(a, b);
        assert_ne!(a, WorldSeed::from_phrase("вавилон "));
    }

    #[test]
    fn random_seeds_differ() {
        assert_ne!(WorldSeed::random(), WorldSeed::random());
    }

    #[test]
    fn author_keys_are_distinct() {
        let seed = WorldSeed::from_phrase("тест");
        let first = author_key(&seed, 0);
        assert_eq!(first, author_key(&seed, 0));
        assert_ne!(first, author_key(&seed, 1));
        assert_ne!(first, author_key(&WorldSeed::from_phrase("другой"), 0));
    }

    #[test]
    fn video_and_sound_do_not_collide() {
        let seed = WorldSeed::from_phrase("тест");
        let author = author_key(&seed, 7);
        let video = video_key(&author, 3, 1);
        assert_eq!(video, video_key(&author, 3, 1));
        assert_ne!(video, video_key(&author, 4, 1));
        assert_ne!(video, video_key(&author, 3, 2));
        assert_ne!(video, video_key(&author_key(&seed, 8), 3, 1));
        assert_ne!(video, sound_key(&author, 3, 1));
    }

    #[test]
    fn child_keys_are_stable_and_distinct() {
        let key = video_key(&author_key(&WorldSeed::from_phrase("потомки"), 0), 0, 0);
        assert_eq!(child_key(&key, b"comment:1"), child_key(&key, b"comment:1"));
        assert_ne!(child_key(&key, b"comment:1"), child_key(&key, b"comment:2"));
        assert_ne!(child_key(&key, b"comment:1"), key);
    }

    #[test]
    fn hex_roundtrip() {
        let seed = WorldSeed::from_phrase("hex");
        let parsed = WorldSeed::from_hex(&seed.to_hex()).expect("hex должен разбираться");
        assert_eq!(seed, parsed);
        assert_eq!(seed.to_hex(), seed.to_hex().to_lowercase());
    }

    #[test]
    fn hex_rejects_bad_input() {
        assert!(matches!(
            WorldSeed::from_hex("abc"),
            Err(KeyError::InvalidLength { .. })
        ));
        let mut bad = "0".repeat(63);
        bad.push('z');
        assert!(matches!(
            WorldSeed::from_hex(&bad),
            Err(KeyError::InvalidHexDigit { .. })
        ));
    }
}
