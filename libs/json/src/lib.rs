//! JSON (RFC 8259) as a tree of values: a strict parser and a printer, compact or indented.
//!
//! An object keeps its members in order, duplicates included, and `get` finds the last of a name, as JavaScript does.
//! A number keeps the text that it was parsed from, so printing gives back the same digits, and `as_f64`, `as_i64` and
//! `as_u64` read it on demand.

use std::fmt;

/// The nesting that `parse` allows, as serde_json does: arrays and objects inside each other, 128 deep.
pub const DEFAULT_MAX_DEPTH: usize = 128;

/// A JSON value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Value>),
    /// Members in document order. Names may repeat.
    Object(Vec<(String, Value)>),
}

/// A JSON number, kept as its text, which follows RFC 8259's grammar. Two numbers are equal if their texts are, so
/// `1` and `1.0` differ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Number {
    text: String,
}

impl Number {
    /// The number's text, as parsed or printed.
    pub fn as_str(&self) -> &str {
        self.text.as_str()
    }

    /// The nearest `f64`, unless it is too large to be finite.
    pub fn as_f64(&self) -> Option<f64> {
        match self.text.as_str().parse::<f64>() {
            Ok(value) if value.is_finite() => Some(value),
            _ => None,
        }
    }

    /// The number, if it is written as an integer (no fraction or exponent) that fits.
    pub fn as_i64(&self) -> Option<i64> {
        self.text.as_str().parse::<i64>().ok()
    }

    /// The number, if it is written as a non-negative integer that fits.
    pub fn as_u64(&self) -> Option<u64> {
        self.text.as_str().parse::<u64>().ok()
    }

    pub fn from_i64(value: i64) -> Number {
        Number { text: format!("{}", value) }
    }

    pub fn from_u64(value: u64) -> Number {
        Number { text: format!("{}", value) }
    }

    /// `None` for a NaN or an infinity, which JSON can't write.
    pub fn from_f64(value: f64) -> Option<Number> {
        if !value.is_finite() {
            return None;
        }
        let text = format!("{}", value);
        // `{}` writes `-0` for negative zero, and never an exponent or a NaN, so the text is valid JSON.
        Some(Number { text })
    }
}

impl Value {
    pub fn is_null(&self) -> bool {
        match self {
            Value::Null => true,
            _ => false,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_number(&self) -> Option<&Number> {
        match self {
            Value::Number(number) => Some(number),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(number) => number.as_f64(),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Number(number) => number.as_i64(),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Value::Number(number) => number.as_u64(),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(text) => Some(text.as_str()),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&Vec<(String, Value)>> {
        match self {
            Value::Object(members) => Some(members),
            _ => None,
        }
    }

    /// The last member of an object with this name.
    pub fn get(&self, name: &str) -> Option<&Value> {
        let members = match self {
            Value::Object(members) => members,
            _ => return None,
        };
        let mut index = members.len();
        while index > 0 {
            index -= 1;
            if members[index].0.as_str() == name {
                return Some(&members[index].1);
            }
        }
        None
    }

    /// An element of an array.
    pub fn at(&self, index: usize) -> Option<&Value> {
        match self {
            Value::Array(items) => items.get(index),
            _ => None,
        }
    }

    /// Compact JSON, with no spaces or newlines.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        write_value(&mut out, self, None, 0);
        out
    }

    /// JSON indented by two spaces, with `": "` after names, as `JSON.stringify(v, null, 2)` writes.
    pub fn to_json_pretty(&self) -> String {
        let mut out = String::new();
        write_value(&mut out, self, Some(2), 0);
        out
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.to_json().as_str())
    }
}

fn indent(out: &mut String, width: Option<usize>, level: usize) {
    if let Some(width) = width {
        out.push('\n');
        let mut count = 0;
        while count < width * level {
            out.push(' ');
            count += 1;
        }
    }
}

fn write_value(out: &mut String, value: &Value, width: Option<usize>, level: usize) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(number) => out.push_str(number.text.as_str()),
        Value::String(text) => write_string(out, text.as_str()),
        Value::Array(items) => {
            out.push('[');
            let mut index = 0;
            while index < items.len() {
                if index > 0 {
                    out.push(',');
                }
                indent(out, width, level + 1);
                write_value(out, &items[index], width, level + 1);
                index += 1;
            }
            if !items.is_empty() {
                indent(out, width, level);
            }
            out.push(']');
        }
        Value::Object(members) => {
            out.push('{');
            let mut index = 0;
            while index < members.len() {
                if index > 0 {
                    out.push(',');
                }
                indent(out, width, level + 1);
                write_string(out, members[index].0.as_str());
                out.push(':');
                if width.is_some() {
                    out.push(' ');
                }
                write_value(out, &members[index].1, width, level + 1);
                index += 1;
            }
            if !members.is_empty() {
                indent(out, width, level);
            }
            out.push('}');
        }
    }
}

const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

/// A JSON string: `"` and `\` escaped, control characters as `\n` and the like or `\u00XX`, the rest as it is.
fn write_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            _ => {
                let code = c as u32;
                if code < 0x20 {
                    out.push_str("\\u00");
                    out.push(HEX_DIGITS[(code >> 4) as usize] as char);
                    out.push(HEX_DIGITS[(code & 0xf) as usize] as char);
                } else {
                    out.push(c);
                }
            }
        }
    }
    out.push('"');
}

/// Why a text isn't JSON.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The text ended inside a value, or had none.
    UnexpectedEnd,
    /// This byte can't come here.
    UnexpectedByte(u8),
    /// A number that breaks the grammar, such as `01`, `1.` or `+1`.
    InvalidNumber,
    /// A backslash followed by something other than `"\/bfnrtu`.
    InvalidEscape,
    /// A `\u` escape with bad hex digits, or a surrogate that isn't half of a pair.
    InvalidUnicodeEscape,
    /// A raw control character (below U+0020) in a string.
    ControlCharacter,
    /// More than whitespace after the value.
    TrailingCharacters,
    /// Arrays and objects nested deeper than the limit.
    TooDeep,
}

/// Why and where parsing stopped. `offset` counts bytes from the start of the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub reason: Reason,
    pub offset: usize,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.reason {
            Reason::UnexpectedEnd => "unexpected end of text",
            Reason::UnexpectedByte(_) => "unexpected character",
            Reason::InvalidNumber => "invalid number",
            Reason::InvalidEscape => "invalid escape",
            Reason::InvalidUnicodeEscape => "invalid unicode escape",
            Reason::ControlCharacter => "control character in string",
            Reason::TrailingCharacters => "trailing characters",
            Reason::TooDeep => "nested too deeply",
        };
        write!(f, "{} at byte {}", what, self.offset)
    }
}

/// Parses one JSON value, with whitespace around it, nested at most `DEFAULT_MAX_DEPTH` deep.
pub fn parse(text: &str) -> Result<Value, ParseError> {
    parse_with_max_depth(text, DEFAULT_MAX_DEPTH)
}

/// Like `parse`, with another limit on nesting. With 0, only a scalar is accepted.
pub fn parse_with_max_depth(text: &str, max_depth: usize) -> Result<Value, ParseError> {
    let mut reader = Reader { bytes: text.as_bytes(), at: 0, depth: 0, max_depth };
    reader.skip_whitespace();
    let value = reader.value()?;
    reader.skip_whitespace();
    if reader.at < reader.bytes.len() {
        return Err(reader.error(Reason::TrailingCharacters));
    }
    Ok(value)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    depth: usize,
    max_depth: usize,
}

impl<'a> Reader<'a> {
    fn error(&self, reason: Reason) -> ParseError {
        ParseError { reason, offset: self.at }
    }

    fn peek(&self) -> Option<u8> {
        if self.at < self.bytes.len() { Some(self.bytes[self.at]) } else { None }
    }

    fn unexpected(&self) -> ParseError {
        match self.peek() {
            Some(byte) => self.error(Reason::UnexpectedByte(byte)),
            None => self.error(Reason::UnexpectedEnd),
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(byte) = self.peek() {
            if byte == b' ' || byte == b'\t' || byte == b'\n' || byte == b'\r' {
                self.at += 1;
            } else {
                break;
            }
        }
    }

    fn expect_word(&mut self, word: &[u8], value: Value) -> Result<Value, ParseError> {
        let mut index = 0;
        while index < word.len() {
            if self.peek() != Some(word[index]) {
                return Err(self.unexpected());
            }
            self.at += 1;
            index += 1;
        }
        Ok(value)
    }

    fn value(&mut self) -> Result<Value, ParseError> {
        match self.peek() {
            None => Err(self.error(Reason::UnexpectedEnd)),
            Some(b'n') => self.expect_word(b"null", Value::Null),
            Some(b't') => self.expect_word(b"true", Value::Bool(true)),
            Some(b'f') => self.expect_word(b"false", Value::Bool(false)),
            Some(b'"') => {
                let text = self.string()?;
                Ok(Value::String(text))
            }
            Some(b'[') => self.array(),
            Some(b'{') => self.object(),
            Some(b'-') => self.number(),
            Some(byte) if byte >= b'0' && byte <= b'9' => self.number(),
            Some(byte) => Err(self.error(Reason::UnexpectedByte(byte))),
        }
    }

    fn enter(&mut self) -> Result<(), ParseError> {
        if self.depth == self.max_depth {
            return Err(self.error(Reason::TooDeep));
        }
        self.depth += 1;
        Ok(())
    }

    fn array(&mut self) -> Result<Value, ParseError> {
        self.enter()?;
        self.at += 1;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.at += 1;
            self.depth -= 1;
            return Ok(Value::Array(items));
        }
        loop {
            self.skip_whitespace();
            items.push(self.value()?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b']') => {
                    self.at += 1;
                    self.depth -= 1;
                    return Ok(Value::Array(items));
                }
                _ => return Err(self.unexpected()),
            }
        }
    }

    fn object(&mut self) -> Result<Value, ParseError> {
        self.enter()?;
        self.at += 1;
        let mut members = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.at += 1;
            self.depth -= 1;
            return Ok(Value::Object(members));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(self.unexpected());
            }
            let name = self.string()?;
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return Err(self.unexpected());
            }
            self.at += 1;
            self.skip_whitespace();
            let value = self.value()?;
            members.push((name, value));
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    self.depth -= 1;
                    return Ok(Value::Object(members));
                }
                _ => return Err(self.unexpected()),
            }
        }
    }

    fn digits(&mut self) -> usize {
        let start = self.at;
        while let Some(byte) = self.peek() {
            if byte >= b'0' && byte <= b'9' {
                self.at += 1;
            } else {
                break;
            }
        }
        self.at - start
    }

    fn number(&mut self) -> Result<Value, ParseError> {
        let start = self.at;
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.at += 1;
                if let Some(byte) = self.peek() {
                    if byte >= b'0' && byte <= b'9' {
                        return Err(self.error(Reason::InvalidNumber));
                    }
                }
            }
            Some(byte) if byte >= b'1' && byte <= b'9' => {
                self.digits();
            }
            _ => return Err(self.error(Reason::InvalidNumber)),
        }
        if self.peek() == Some(b'.') {
            self.at += 1;
            if self.digits() == 0 {
                return Err(self.error(Reason::InvalidNumber));
            }
        }
        if self.peek() == Some(b'e') || self.peek() == Some(b'E') {
            self.at += 1;
            if self.peek() == Some(b'+') || self.peek() == Some(b'-') {
                self.at += 1;
            }
            if self.digits() == 0 {
                return Err(self.error(Reason::InvalidNumber));
            }
        }
        // The number is ASCII, so this can't fail.
        let digits = &self.bytes[start..self.at];
        match String::from_utf8(digits.to_vec()) {
            Ok(text) => Ok(Value::Number(Number { text })),
            Err(_) => Err(self.error(Reason::InvalidNumber)),
        }
    }

    fn hex4(&mut self) -> Result<u32, ParseError> {
        let mut code: u32 = 0;
        let mut count = 0;
        while count < 4 {
            let digit = match self.peek() {
                Some(byte) if byte >= b'0' && byte <= b'9' => byte - b'0',
                Some(byte) if byte >= b'a' && byte <= b'f' => byte - b'a' + 10,
                Some(byte) if byte >= b'A' && byte <= b'F' => byte - b'A' + 10,
                Some(_) => return Err(self.error(Reason::InvalidUnicodeEscape)),
                None => return Err(self.error(Reason::UnexpectedEnd)),
            };
            code = code << 4 | digit as u32;
            self.at += 1;
            count += 1;
        }
        Ok(code)
    }

    /// The code point of a `\u` escape, just after its `u`, with the second half of a surrogate pair.
    fn unicode_escape(&mut self) -> Result<char, ParseError> {
        let start = self.at - 2;
        let first = self.hex4()?;
        let code = if first >= 0xd800 && first < 0xdc00 {
            if self.peek() != Some(b'\\') {
                return Err(ParseError { reason: Reason::InvalidUnicodeEscape, offset: start });
            }
            self.at += 1;
            if self.peek() != Some(b'u') {
                return Err(ParseError { reason: Reason::InvalidUnicodeEscape, offset: start });
            }
            self.at += 1;
            let second = self.hex4()?;
            if second < 0xdc00 || second >= 0xe000 {
                return Err(ParseError { reason: Reason::InvalidUnicodeEscape, offset: start });
            }
            0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00)
        } else if first >= 0xdc00 && first < 0xe000 {
            return Err(ParseError { reason: Reason::InvalidUnicodeEscape, offset: start });
        } else {
            first
        };
        match char::from_u32(code) {
            Some(c) => Ok(c),
            None => Err(ParseError { reason: Reason::InvalidUnicodeEscape, offset: start }),
        }
    }

    /// A string, from its opening quote. The text is UTF-8 already, and this splits it only at ASCII bytes.
    fn string(&mut self) -> Result<String, ParseError> {
        self.at += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let byte = match self.peek() {
                Some(byte) => byte,
                None => return Err(self.error(Reason::UnexpectedEnd)),
            };
            if byte == b'"' {
                self.at += 1;
                break;
            }
            if byte < 0x20 {
                return Err(self.error(Reason::ControlCharacter));
            }
            if byte != b'\\' {
                out.push(byte);
                self.at += 1;
                continue;
            }
            self.at += 1;
            let escaped = match self.peek() {
                Some(escaped) => escaped,
                None => return Err(self.error(Reason::UnexpectedEnd)),
            };
            self.at += 1;
            match escaped {
                b'"' => out.push(b'"'),
                b'\\' => out.push(b'\\'),
                b'/' => out.push(b'/'),
                b'b' => out.push(8),
                b'f' => out.push(12),
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b't' => out.push(b'\t'),
                b'u' => {
                    let c = self.unicode_escape()?;
                    let mut buffer = [0u8; 4];
                    out.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
                }
                _ => {
                    self.at -= 1;
                    return Err(self.error(Reason::InvalidEscape));
                }
            }
        }
        match String::from_utf8(out) {
            Ok(text) => Ok(text),
            Err(_) => Err(self.error(Reason::UnexpectedEnd)),
        }
    }
}

#[cfg(test)]
mod tests;
