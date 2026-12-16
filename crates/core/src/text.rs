//! Вавилонский текст: ники, подписи и прочие строки мира.
//!
//! Управляем только алфавитами и их вероятностями. Один и тот же ключ всегда
//! даёт одну и ту же строку.

use crate::Key;
use crate::content::Rng;
use crate::settings::Alphabets;

const RU_LETTERS: &str = "абвгдежзиклмнопрстуфхцчшщыэюя";
const EN_LETTERS: &str = "abcdefghijklmnopqrstuvwxyz";
const DIGITS: &str = "0123456789";

/// Свой поток случайности на каждую роль строки: имя не совпадает с подписью.
fn rng_for(key: &Key, role: &[u8]) -> Rng {
    let mut hasher = blake3::Hasher::new();
    hasher.update(key.as_bytes());
    hasher.update(role);
    let digest = hasher.finalize();
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&digest.as_bytes()[..8]);
    Rng::from_bytes(bytes)
}

fn pick_letter(rng: &mut Rng, alphabets: Alphabets) -> char {
    let table = if rng.f32() < alphabets.ru_chance() {
        RU_LETTERS
    } else {
        EN_LETTERS
    };
    let index = (rng.next_u64() % table.chars().count() as u64) as usize;
    table.chars().nth(index).unwrap_or('?')
}

fn pick_word(rng: &mut Rng, alphabets: Alphabets, min: usize, max: usize) -> String {
    let length = min + (rng.next_u64() % (max - min + 1) as u64) as usize;
    let mut word = String::with_capacity(length);
    for position in 0..length {
        // Изредка цифры, чтобы ники не выглядели как чистый словарь.
        if position > 0 && rng.f32() < 0.08 {
            let index = (rng.next_u64() % DIGITS.chars().count() as u64) as usize;
            word.push(DIGITS.chars().nth(index).unwrap_or('0'));
        } else {
            word.push(pick_letter(rng, alphabets));
        }
    }
    word
}

/// Ник автора без собаки: её добавляет интерфейс.
pub fn author_name(key: &Key, alphabets: Alphabets) -> String {
    let mut rng = rng_for(key, b"author-name");
    let words = 1 + (rng.next_u64() % 2) as usize;
    let mut name = String::new();
    for index in 0..words {
        if index > 0 {
            name.push('_');
        }
        name.push_str(&pick_word(&mut rng, alphabets, 4, 9));
    }
    name
}

/// Подпись под видео: несколько случайных слов, иногда с решёткой.
pub fn caption(key: &Key, alphabets: Alphabets) -> String {
    let mut rng = rng_for(key, b"caption");
    let words = 2 + (rng.next_u64() % 5) as usize;
    let mut caption = String::new();
    for index in 0..words {
        if index > 0 {
            caption.push(' ');
        }
        if rng.f32() < 0.15 {
            caption.push('#');
        }
        caption.push_str(&pick_word(&mut rng, alphabets, 2, 10));
    }
    caption
}

/// Название звука: тоже вавилонское.
pub fn sound_name(key: &Key, alphabets: Alphabets) -> String {
    let mut rng = rng_for(key, b"sound-name");
    let words = 1 + (rng.next_u64() % 3) as usize;
    let mut name = String::new();
    for index in 0..words {
        if index > 0 {
            name.push(' ');
        }
        name.push_str(&pick_word(&mut rng, alphabets, 3, 8));
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WorldSeed;

    fn key(ticket: u64) -> Key {
        let seed = WorldSeed::from_phrase("текст");
        crate::author_key(&seed, ticket)
    }

    #[test]
    fn text_is_deterministic() {
        let alphabets = Alphabets::default();
        assert_eq!(
            author_name(&key(1), alphabets),
            author_name(&key(1), alphabets)
        );
        assert_eq!(caption(&key(1), alphabets), caption(&key(1), alphabets));
    }

    #[test]
    fn names_differ_between_authors() {
        let alphabets = Alphabets::default();
        let first = author_name(&key(1), alphabets);
        let second = author_name(&key(2), alphabets);
        assert_ne!(first, second);
    }

    #[test]
    fn name_uses_only_allowed_alphabets() {
        let alphabets = Alphabets::default();
        for ticket in 0..64 {
            let name = author_name(&key(ticket), alphabets);
            assert!(
                name.chars().all(|c| {
                    RU_LETTERS.contains(c)
                        || EN_LETTERS.contains(c)
                        || c == '_'
                        || c.is_ascii_digit()
                }),
                "недопустимый символ в имени {name}"
            );
        }
    }

    #[test]
    fn russian_only_setting_produces_cyrillic() {
        let alphabets = Alphabets { ru: 1.0, en: 0.0 };
        let name = author_name(&key(5), alphabets);
        assert!(
            name.chars().any(|c| RU_LETTERS.contains(c)),
            "ожидалась кириллица: {name}"
        );
        assert!(!name.chars().any(|c| EN_LETTERS.contains(c)), "{name}");
    }

    #[test]
    fn caption_has_spaces_and_shapes() {
        let alphabets = Alphabets::default();
        let caption = caption(&key(3), alphabets);
        assert!(caption.contains(' '), "подпись без пробелов: {caption}");
        assert!(!caption.contains('@'));
    }
}
