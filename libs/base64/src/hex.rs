//! Hex (base16, RFC 4648 section 8). Encoding gives lowercase or uppercase, and decoding takes either.

use std::fmt;

/// Why some text isn't hex.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HexError {
    /// An odd number of digits.
    OddLength,
    /// The byte at this index isn't a hex digit.
    InvalidByte(usize, u8),
}

impl fmt::Display for HexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            HexError::OddLength => write!(f, "odd number of hex digits"),
            HexError::InvalidByte(index, byte) => write!(f, "invalid hex digit {} at offset {}", byte, index),
        }
    }
}

const LOWER: &[u8; 16] = b"0123456789abcdef";
const UPPER: &[u8; 16] = b"0123456789ABCDEF";

fn encode_with(input: &[u8], digits: &[u8; 16]) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for &byte in input {
        out.push(digits[(byte >> 4) as usize] as char);
        out.push(digits[(byte & 0xf) as usize] as char);
    }
    out
}

/// Lowercase hex, two digits a byte.
pub fn encode(input: &[u8]) -> String {
    encode_with(input, LOWER)
}

/// Uppercase hex, two digits a byte.
pub fn encode_upper(input: &[u8]) -> String {
    encode_with(input, UPPER)
}

fn digit_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Decodes hex in either case. An odd length is refused before any digit is looked at.
pub fn decode(input: &str) -> Result<Vec<u8>, HexError> {
    let bytes = input.as_bytes();
    if bytes.len() % 2 != 0 {
        return Err(HexError::OddLength);
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut index = 0;
    while index < bytes.len() {
        let high = match digit_value(bytes[index]) {
            Some(value) => value,
            None => return Err(HexError::InvalidByte(index, bytes[index])),
        };
        let low = match digit_value(bytes[index + 1]) {
            Some(value) => value,
            None => return Err(HexError::InvalidByte(index + 1, bytes[index + 1])),
        };
        out.push(high << 4 | low);
        index += 2;
    }
    Ok(out)
}
