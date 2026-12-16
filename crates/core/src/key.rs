use serde::{Deserialize, Serialize};
use thiserror::Error;

/// 256-битный ключ. Все ключи мира — потомки зерна и различаются доменной меткой.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key([u8; Self::LEN]);

impl Key {
    pub const LEN: usize = 32;

    pub const fn from_bytes(bytes: [u8; Self::LEN]) -> Self {
        Self(bytes)
    }

    pub const fn as_bytes(&self) -> &[u8; Self::LEN] {
        &self.0
    }

    /// Hex в нижнем регистре — то, что видит человек в настройках и ссылках.
    pub fn to_hex(self) -> String {
        let mut out = String::with_capacity(Self::LEN * 2);
        for byte in self.0 {
            out.push(char::from_digit((byte >> 4) as u32, 16).unwrap_or('0'));
            out.push(char::from_digit((byte & 0xf) as u32, 16).unwrap_or('0'));
        }
        out
    }

    pub fn from_hex(text: &str) -> Result<Self, KeyError> {
        let bytes = text.as_bytes();
        if bytes.len() != Self::LEN * 2 {
            return Err(KeyError::InvalidLength { got: bytes.len() });
        }
        let mut out = [0u8; Self::LEN];
        for (index, pair) in bytes.chunks_exact(2).enumerate() {
            let hi = hex_digit(pair[0], index * 2)?;
            let lo = hex_digit(pair[1], index * 2 + 1)?;
            out[index] = (hi << 4) | lo;
        }
        Ok(Self(out))
    }
}

fn hex_digit(byte: u8, at: usize) -> Result<u8, KeyError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(KeyError::InvalidHexDigit { at }),
    }
}

impl std::fmt::Display for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Key({}…)", &self.to_hex()[..8])
    }
}

impl Serialize for Key {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::from_hex(&text).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum KeyError {
    #[error("ключ должен быть {want} hex-символов, получено {got}", want = Key::LEN * 2)]
    InvalidLength { got: usize },
    #[error("недопустимый hex-символ в позиции {at}")]
    InvalidHexDigit { at: usize },
}
