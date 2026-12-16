//! Вавилонский текст: ники, подписи и прочие строки мира.
//!
//! Язык строки выбирается один раз: бот в одном сообщении говорит только на
//! одном языке. В настройках задаётся шанс английского, от 0 до 1.

use crate::Key;
use crate::content::Rng;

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

/// Алфавит строки: один на всю строку.
fn alphabet(rng: &mut Rng, english_chance: f32) -> &'static str {
    if rng.f32() < english_chance.clamp(0.0, 1.0) {
        EN_LETTERS
    } else {
        RU_LETTERS
    }
}

fn pick_letter(rng: &mut Rng, letters: &str) -> char {
    let index = (rng.next_u64() % letters.chars().count() as u64) as usize;
    letters.chars().nth(index).unwrap_or('?')
}

fn pick_word(rng: &mut Rng, letters: &str, min: usize, max: usize) -> String {
    let length = min + (rng.next_u64() % (max - min + 1) as u64) as usize;
    let mut word = String::with_capacity(length);
    for position in 0..length {
        // Изредка цифры, чтобы ники не выглядели как чистый словарь.
        if position > 0 && rng.f32() < 0.08 {
            let index = (rng.next_u64() % DIGITS.chars().count() as u64) as usize;
            word.push(DIGITS.chars().nth(index).unwrap_or('0'));
        } else {
            word.push(pick_letter(rng, letters));
        }
    }
    word
}

/// Ник автора без собаки: её добавляет интерфейс.
pub fn author_name(key: &Key, english_chance: f32) -> String {
    let mut rng = rng_for(key, b"author-name");
    let letters = alphabet(&mut rng, english_chance);
    let words = 1 + (rng.next_u64() % 2) as usize;
    let mut name = String::new();
    for index in 0..words {
        if index > 0 {
            name.push('_');
        }
        name.push_str(&pick_word(&mut rng, letters, 4, 9));
    }
    name
}

/// Подпись под видео: несколько случайных слов одного языка.
pub fn caption(key: &Key, english_chance: f32) -> String {
    let mut rng = rng_for(key, b"caption");
    let letters = alphabet(&mut rng, english_chance);
    let words = 2 + (rng.next_u64() % 5) as usize;
    let mut caption = String::new();
    for index in 0..words {
        if index > 0 {
            caption.push(' ');
        }
        if rng.f32() < 0.15 {
            caption.push('#');
        }
        caption.push_str(&pick_word(&mut rng, letters, 2, 10));
    }
    caption
}

/// Название звука: тоже вавилонское.
pub fn sound_name(key: &Key, english_chance: f32) -> String {
    let mut rng = rng_for(key, b"sound-name");
    let letters = alphabet(&mut rng, english_chance);
    let words = 1 + (rng.next_u64() % 3) as usize;
    let mut name = String::new();
    for index in 0..words {
        if index > 0 {
            name.push(' ');
        }
        name.push_str(&pick_word(&mut rng, letters, 3, 8));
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

    fn has_ru(text: &str) -> bool {
        text.chars().any(|c| RU_LETTERS.contains(c))
    }

    fn has_en(text: &str) -> bool {
        text.chars().any(|c| EN_LETTERS.contains(c))
    }

    #[test]
    fn text_is_deterministic() {
        assert_eq!(author_name(&key(1), 0.5), author_name(&key(1), 0.5));
        assert_eq!(caption(&key(1), 0.5), caption(&key(1), 0.5));
    }

    #[test]
    fn names_differ_between_authors() {
        assert_ne!(author_name(&key(1), 0.5), author_name(&key(2), 0.5));
    }

    #[test]
    fn name_uses_only_allowed_alphabets() {
        for ticket in 0..64 {
            let name = author_name(&key(ticket), 0.5);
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
    fn one_language_per_string() {
        for ticket in 0..64 {
            let caption = caption(&key(ticket), 0.5);
            assert!(
                !(has_ru(&caption) && has_en(&caption)),
                "строка смешала алфавиты: {caption}"
            );
        }
    }

    #[test]
    fn chance_zero_speaks_russian_only() {
        for ticket in 0..64 {
            let name = author_name(&key(ticket), 0.0);
            assert!(has_ru(&name), "ожидалась кириллица: {name}");
            assert!(!has_en(&name), "латиница при нулевом шансе: {name}");
        }
    }

    #[test]
    fn chance_one_speaks_english_only() {
        for ticket in 0..64 {
            let name = author_name(&key(ticket), 1.0);
            assert!(has_en(&name), "ожидалась латиница: {name}");
            assert!(!has_ru(&name), "кириллица при полном шансе: {name}");
        }
    }

    #[test]
    fn caption_has_spaces_and_shapes() {
        let caption = caption(&key(3), 0.5);
        assert!(caption.contains(' '), "подпись без пробелов: {caption}");
        assert!(!caption.contains('@'));
    }
}
