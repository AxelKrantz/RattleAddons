//! Base64 (RFC 4648, sections 4 and 5) and hex.
//!
//! Decoding is strict: it refuses bytes outside the alphabet, wrong padding, and a last symbol whose
//! unused bits aren't zero, so each byte string has exactly one encoding that decodes to it.

use std::fmt;

pub mod hex;

/// Which 64 symbols to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alphabet {
    /// `A-Z a-z 0-9 + /`, RFC 4648 section 4.
    Standard,
    /// `A-Z a-z 0-9 - _`, RFC 4648 section 5, safe in URLs and file names.
    UrlSafe,
}

/// Why some text isn't base64.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// The byte at this index isn't in the alphabet, and isn't padding where padding may be.
    InvalidByte(usize, u8),
    /// The length can't be that of an encoding: one symbol left over, or a padded text whose length isn't a multiple of 4.
    InvalidLength,
    /// Padding is missing, or there is padding where none is allowed, or too much of it.
    InvalidPadding,
    /// The last symbol, at this index, has unused bits that aren't zero.
    InvalidLastSymbol(usize, u8),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            DecodeError::InvalidByte(index, byte) => write!(f, "invalid byte {} at offset {}", byte, index),
            DecodeError::InvalidLength => write!(f, "invalid length"),
            DecodeError::InvalidPadding => write!(f, "invalid padding"),
            DecodeError::InvalidLastSymbol(index, byte) => {
                write!(f, "invalid last symbol {} at offset {}", byte, index)
            }
        }
    }
}

const STANDARD_SYMBOLS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL_SAFE_SYMBOLS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn symbols(alphabet: Alphabet) -> &'static [u8; 64] {
    match alphabet {
        Alphabet::Standard => STANDARD_SYMBOLS,
        Alphabet::UrlSafe => URL_SAFE_SYMBOLS,
    }
}

/// The 6-bit value of a symbol, or `None` if it isn't one.
fn value_of(byte: u8, alphabet: Alphabet) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' if alphabet == Alphabet::Standard => Some(62),
        b'/' if alphabet == Alphabet::Standard => Some(63),
        b'-' if alphabet == Alphabet::UrlSafe => Some(62),
        b'_' if alphabet == Alphabet::UrlSafe => Some(63),
        _ => None,
    }
}

/// The length of the encoding of `length` bytes.
pub fn encoded_len(length: usize, pad: bool) -> usize {
    let whole = length / 3 * 4;
    match length % 3 {
        0 => whole,
        rest => {
            if pad {
                whole + 4
            } else {
                whole + rest + 1
            }
        }
    }
}

/// Encodes `input`, with `=` padding to a multiple of 4 symbols if `pad`.
pub fn encode_config(input: &[u8], alphabet: Alphabet, pad: bool) -> String {
    let table = symbols(alphabet);
    let mut out = String::with_capacity(encoded_len(input.len(), pad));
    let mut index = 0;
    while index + 3 <= input.len() {
        let group = (input[index] as u32) << 16 | (input[index + 1] as u32) << 8 | input[index + 2] as u32;
        out.push(table[(group >> 18) as usize & 63] as char);
        out.push(table[(group >> 12) as usize & 63] as char);
        out.push(table[(group >> 6) as usize & 63] as char);
        out.push(table[group as usize & 63] as char);
        index += 3;
    }
    let rest = input.len() - index;
    if rest == 1 {
        let group = (input[index] as u32) << 16;
        out.push(table[(group >> 18) as usize & 63] as char);
        out.push(table[(group >> 12) as usize & 63] as char);
        if pad {
            out.push_str("==");
        }
    } else if rest == 2 {
        let group = (input[index] as u32) << 16 | (input[index + 1] as u32) << 8;
        out.push(table[(group >> 18) as usize & 63] as char);
        out.push(table[(group >> 12) as usize & 63] as char);
        out.push(table[(group >> 6) as usize & 63] as char);
        if pad {
            out.push('=');
        }
    }
    out
}

/// Decodes `input`. If `pad`, the input must be padded to a multiple of 4 symbols; otherwise it must have no padding.
pub fn decode_config(input: &str, alphabet: Alphabet, pad: bool) -> Result<Vec<u8>, DecodeError> {
    let bytes = input.as_bytes();
    let mut end = bytes.len();
    if pad {
        if end % 4 != 0 {
            return Err(DecodeError::InvalidLength);
        }
        if end > 0 && bytes[end - 1] == b'=' {
            end -= 1;
            if bytes[end - 1] == b'=' {
                end -= 1;
            }
        }
    }
    // Any `=` that is left is either too much padding or padding where none may be.
    let mut index = 0;
    while index < end {
        if bytes[index] == b'=' {
            return Err(DecodeError::InvalidPadding);
        }
        index += 1;
    }
    if end % 4 == 1 {
        return Err(DecodeError::InvalidLength);
    }

    let mut out = Vec::with_capacity(end / 4 * 3 + 2);
    let mut group: u32 = 0;
    let mut count = 0;
    index = 0;
    while index < end {
        let byte = bytes[index];
        let value = match value_of(byte, alphabet) {
            Some(value) => value,
            None => return Err(DecodeError::InvalidByte(index, byte)),
        };
        group = group << 6 | value as u32;
        count += 1;
        if count == 4 {
            out.push((group >> 16) as u8);
            out.push((group >> 8) as u8);
            out.push(group as u8);
            group = 0;
            count = 0;
        }
        index += 1;
    }
    if count == 2 {
        if group & 0xf != 0 {
            return Err(DecodeError::InvalidLastSymbol(end - 1, bytes[end - 1]));
        }
        out.push((group >> 4) as u8);
    } else if count == 3 {
        if group & 0x3 != 0 {
            return Err(DecodeError::InvalidLastSymbol(end - 1, bytes[end - 1]));
        }
        out.push((group >> 10) as u8);
        out.push((group >> 2) as u8);
    }
    Ok(out)
}

/// Standard alphabet, padded: what most tools mean by base64.
pub fn encode(input: &[u8]) -> String {
    encode_config(input, Alphabet::Standard, true)
}

/// Standard alphabet, padding required.
pub fn decode(input: &str) -> Result<Vec<u8>, DecodeError> {
    decode_config(input, Alphabet::Standard, true)
}

/// URL-safe alphabet, no padding, as in JWTs.
pub fn encode_url(input: &[u8]) -> String {
    encode_config(input, Alphabet::UrlSafe, false)
}

/// URL-safe alphabet, padding refused.
pub fn decode_url(input: &str) -> Result<Vec<u8>, DecodeError> {
    decode_config(input, Alphabet::UrlSafe, false)
}

#[cfg(test)]
mod tests;
