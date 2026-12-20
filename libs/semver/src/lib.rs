//! Semantic Versioning 2.0.0 (semver.org): parsing, printing and precedence of versions, and requirements such as
//! `>=1.2, <2` or `^0.3.1` with Cargo's meaning.
//!
//! `==` on two `Version`s compares every part, build metadata included. Precedence, which ignores build metadata, is
//! `cmp_precedence`; sort with `list.sort_by(|a, b| a.cmp_precedence(b))`.

use std::cmp::Ordering;
use std::fmt;

/// A version: `MAJOR.MINOR.PATCH`, then optional `-` prerelease and `+` build identifiers, each kept as its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Vec<String>,
    pub build: Vec<String>,
}

/// Why a text isn't a version or a requirement, and the byte offset where that shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// A requirement with no comparator, or one comparator of a list that is empty.
    Empty(usize),
    /// A numeric part or a numeric prerelease identifier that starts with `0` and has more digits.
    LeadingZero(usize),
    /// A number above `u64::MAX`, which the spec allows but this library refuses, as the `semver` crate does.
    Overflow(usize),
    /// Nothing between two dots, or after `-` or `+`.
    EmptyIdentifier(usize),
    /// A byte that can't come here, or the end of the text where more was needed.
    Unexpected(usize),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Error::Empty(offset) => write!(f, "empty requirement at byte {}", offset),
            Error::LeadingZero(offset) => write!(f, "number with a leading zero at byte {}", offset),
            Error::Overflow(offset) => write!(f, "number too large at byte {}", offset),
            Error::EmptyIdentifier(offset) => write!(f, "empty identifier at byte {}", offset),
            Error::Unexpected(offset) => write!(f, "unexpected character or end at byte {}", offset),
        }
    }
}

impl Version {
    pub fn new(major: u64, minor: u64, patch: u64) -> Version {
        Version { major, minor, patch, pre: Vec::new(), build: Vec::new() }
    }

    /// A full version, strictly as the spec's grammar has it: no `v`, no spaces, no missing parts.
    pub fn parse(text: &str) -> Result<Version, Error> {
        let mut reader = Reader { bytes: text.as_bytes(), at: 0 };
        let major = reader.number()?;
        reader.expect(b'.')?;
        let minor = reader.number()?;
        reader.expect(b'.')?;
        let patch = reader.number()?;
        let mut version = Version::new(major, minor, patch);
        if reader.eat(b'-') {
            version.pre = reader.identifiers(true)?;
        }
        if reader.eat(b'+') {
            version.build = reader.identifiers(false)?;
        }
        reader.end()?;
        Ok(version)
    }

    /// Precedence, as section 11 of the spec defines it. Build metadata doesn't count, so two versions that differ only
    /// there are `Equal`.
    pub fn cmp_precedence(&self, other: &Version) -> Ordering {
        let numbers = compare_u64(self.major, other.major);
        if numbers != Ordering::Equal {
            return numbers;
        }
        let numbers = compare_u64(self.minor, other.minor);
        if numbers != Ordering::Equal {
            return numbers;
        }
        let numbers = compare_u64(self.patch, other.patch);
        if numbers != Ordering::Equal {
            return numbers;
        }
        compare_pre(&self.pre, &other.pre)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        write_identifiers(f, "-", &self.pre)?;
        write_identifiers(f, "+", &self.build)
    }
}

fn write_identifiers(f: &mut fmt::Formatter, lead: &str, identifiers: &Vec<String>) -> fmt::Result {
    for index in 0..identifiers.len() {
        let separator = if index == 0 { lead } else { "." };
        write!(f, "{}{}", separator, identifiers[index])?;
    }
    Ok(())
}

fn compare_u64(a: u64, b: u64) -> Ordering {
    if a < b {
        Ordering::Less
    } else if a > b {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// A version with no prerelease comes after one with any. Otherwise identifiers compare in turn: numeric ones as
/// numbers, below any alphanumeric one, and alphanumeric ones by ASCII. If all of the shorter list match, it comes
/// first.
fn compare_pre(a: &Vec<String>, b: &Vec<String>) -> Ordering {
    if a.is_empty() || b.is_empty() {
        return compare_u64(b.len() as u64, a.len() as u64);
    }
    let mut index = 0;
    while index < a.len() && index < b.len() {
        let order = compare_identifier(a[index].as_str(), b[index].as_str());
        if order != Ordering::Equal {
            return order;
        }
        index += 1;
    }
    compare_u64(a.len() as u64, b.len() as u64)
}

fn compare_identifier(a: &str, b: &str) -> Ordering {
    match (is_numeric(a), is_numeric(b)) {
        // Neither has a leading zero, so the longer is the larger, and digits of one length compare as text. This
        // needs no limit on their size.
        (true, true) => {
            let lengths = compare_u64(a.len() as u64, b.len() as u64);
            if lengths != Ordering::Equal { lengths } else { a.cmp(b) }
        }
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => a.cmp(b),
    }
}

fn is_numeric(identifier: &str) -> bool {
    let bytes = identifier.as_bytes();
    for index in 0..bytes.len() {
        if !bytes[index].is_ascii_digit() {
            return false;
        }
    }
    true
}

/// How a comparator compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// `=`
    Exact,
    /// `>`
    Greater,
    /// `>=`
    GreaterEq,
    /// `<`
    Less,
    /// `<=`
    LessEq,
    /// `~`
    Tilde,
    /// `^`, and a version with no operator, as in Cargo.
    Caret,
}

/// One comparator of a requirement. Minor and patch may be left out, as in `>=1.2` or `^1`; a prerelease needs both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparator {
    pub op: Op,
    pub major: u64,
    pub minor: Option<u64>,
    pub patch: Option<u64>,
    pub pre: Vec<String>,
}

/// Comparators that a version has to meet all of, written with commas between them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionReq {
    pub comparators: Vec<Comparator>,
}

impl VersionReq {
    /// Comparators separated by commas, with spaces allowed around operators and commas, as Cargo writes them.
    /// Build metadata, `*` and `x` wildcards and `||` are refused.
    pub fn parse(text: &str) -> Result<VersionReq, Error> {
        let mut reader = Reader { bytes: text.as_bytes(), at: 0 };
        let mut comparators = Vec::new();
        loop {
            reader.spaces();
            if reader.at == reader.bytes.len() || reader.peek() == Some(b',') {
                return Err(Error::Empty(reader.at));
            }
            comparators.push(reader.comparator()?);
            reader.spaces();
            if !reader.eat(b',') {
                break;
            }
        }
        reader.end()?;
        Ok(VersionReq { comparators })
    }

    /// Whether `version` meets every comparator. A version with a prerelease matches only if some comparator names
    /// the same `MAJOR.MINOR.PATCH` with a prerelease too, so `>=1.2.3-alpha` admits `1.2.3-beta` but not `1.3.0-beta`.
    pub fn matches(&self, version: &Version) -> bool {
        for index in 0..self.comparators.len() {
            if !self.comparators[index].matches(version) {
                return false;
            }
        }
        if version.pre.is_empty() {
            return true;
        }
        for index in 0..self.comparators.len() {
            let comparator = &self.comparators[index];
            if comparator.major == version.major
                && comparator.minor == Some(version.minor)
                && comparator.patch == Some(version.patch)
                && !comparator.pre.is_empty()
            {
                return true;
            }
        }
        false
    }
}

impl Comparator {
    /// Whether `version` meets this comparator alone, prereleases ordered by precedence. These are the rules of the
    /// `semver` crate that Cargo uses.
    pub fn matches(&self, version: &Version) -> bool {
        match self.op {
            Op::Exact => self.exact(version),
            Op::Greater => self.greater(version),
            Op::GreaterEq => self.exact(version) || self.greater(version),
            Op::Less => self.less(version),
            Op::LessEq => self.exact(version) || self.less(version),
            Op::Tilde => self.tilde(version),
            Op::Caret => self.caret(version),
        }
    }

    fn exact(&self, version: &Version) -> bool {
        if version.major != self.major {
            return false;
        }
        if let Some(minor) = self.minor {
            if version.minor != minor {
                return false;
            }
        }
        if let Some(patch) = self.patch {
            if version.patch != patch {
                return false;
            }
        }
        compare_pre(&version.pre, &self.pre) == Ordering::Equal
    }

    fn greater(&self, version: &Version) -> bool {
        if version.major != self.major {
            return version.major > self.major;
        }
        let minor = match self.minor {
            Some(minor) => minor,
            None => return false,
        };
        if version.minor != minor {
            return version.minor > minor;
        }
        let patch = match self.patch {
            Some(patch) => patch,
            None => return false,
        };
        if version.patch != patch {
            return version.patch > patch;
        }
        compare_pre(&version.pre, &self.pre) == Ordering::Greater
    }

    fn less(&self, version: &Version) -> bool {
        if version.major != self.major {
            return version.major < self.major;
        }
        let minor = match self.minor {
            Some(minor) => minor,
            None => return false,
        };
        if version.minor != minor {
            return version.minor < minor;
        }
        let patch = match self.patch {
            Some(patch) => patch,
            None => return false,
        };
        if version.patch != patch {
            return version.patch < patch;
        }
        compare_pre(&version.pre, &self.pre) == Ordering::Less
    }

    /// `~1.2.3` is `>=1.2.3, <1.3.0`, `~1.2` is `>=1.2.0, <1.3.0`, and `~1` is `>=1.0.0, <2.0.0`.
    fn tilde(&self, version: &Version) -> bool {
        if version.major != self.major {
            return false;
        }
        if let Some(minor) = self.minor {
            if version.minor != minor {
                return false;
            }
        }
        if let Some(patch) = self.patch {
            if version.patch != patch {
                return version.patch > patch;
            }
        }
        compare_pre(&version.pre, &self.pre) != Ordering::Less
    }

    /// Changes that keep the leftmost nonzero part are compatible: `^1.2.3` is `>=1.2.3, <2.0.0`, `^0.2.3` is
    /// `>=0.2.3, <0.3.0`, `^0.0.3` is `>=0.0.3, <0.0.4`, `^0.0` is `>=0.0.0, <0.1.0` and `^0` is `>=0.0.0, <1.0.0`.
    fn caret(&self, version: &Version) -> bool {
        if version.major != self.major {
            return false;
        }
        let minor = match self.minor {
            Some(minor) => minor,
            None => return true,
        };
        let patch = match self.patch {
            Some(patch) => patch,
            None => {
                return if self.major > 0 { version.minor >= minor } else { version.minor == minor };
            }
        };
        if self.major > 0 {
            if version.minor != minor {
                return version.minor > minor;
            } else if version.patch != patch {
                return version.patch > patch;
            }
        } else if minor > 0 {
            if version.minor != minor {
                return false;
            } else if version.patch != patch {
                return version.patch > patch;
            }
        } else if version.minor != minor || version.patch != patch {
            return false;
        }
        compare_pre(&version.pre, &self.pre) != Ordering::Less
    }
}

impl fmt::Display for Comparator {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let op = match self.op {
            Op::Exact => "=",
            Op::Greater => ">",
            Op::GreaterEq => ">=",
            Op::Less => "<",
            Op::LessEq => "<=",
            Op::Tilde => "~",
            Op::Caret => "^",
        };
        write!(f, "{}{}", op, self.major)?;
        if let Some(minor) = self.minor {
            write!(f, ".{}", minor)?;
        }
        if let Some(patch) = self.patch {
            write!(f, ".{}", patch)?;
        }
        write_identifiers(f, "-", &self.pre)
    }
}

impl fmt::Display for VersionReq {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for index in 0..self.comparators.len() {
            if index > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{}", self.comparators[index])?;
        }
        Ok(())
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn peek(&self) -> Option<u8> {
        if self.at < self.bytes.len() { Some(self.bytes[self.at]) } else { None }
    }

    fn eat(&mut self, byte: u8) -> bool {
        if self.peek() == Some(byte) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, byte: u8) -> Result<(), Error> {
        if self.eat(byte) { Ok(()) } else { Err(Error::Unexpected(self.at)) }
    }

    fn end(&self) -> Result<(), Error> {
        if self.at == self.bytes.len() { Ok(()) } else { Err(Error::Unexpected(self.at)) }
    }

    fn spaces(&mut self) {
        while self.peek() == Some(b' ') {
            self.at += 1;
        }
    }

    /// `0`, or digits that don't start with `0`.
    fn number(&mut self) -> Result<u64, Error> {
        let start = self.at;
        let mut value: u64 = 0;
        while let Some(byte) = self.peek() {
            if !byte.is_ascii_digit() {
                break;
            }
            if self.at > start && self.bytes[start] == b'0' {
                return Err(Error::LeadingZero(start));
            }
            value = match value.checked_mul(10) {
                Some(tens) => match tens.checked_add((byte - b'0') as u64) {
                    Some(next) => next,
                    None => return Err(Error::Overflow(start)),
                },
                None => return Err(Error::Overflow(start)),
            };
            self.at += 1;
        }
        if self.at == start { Err(Error::Unexpected(start)) } else { Ok(value) }
    }

    /// Dot-separated runs of ASCII letters, digits and `-`. In a prerelease, a run of digits alone has no leading zero.
    fn identifiers(&mut self, prerelease: bool) -> Result<Vec<String>, Error> {
        let mut identifiers = Vec::new();
        loop {
            let start = self.at;
            while let Some(byte) = self.peek() {
                if !(byte.is_ascii_alphanumeric() || byte == b'-') {
                    break;
                }
                self.at += 1;
            }
            if self.at == start {
                return Err(Error::EmptyIdentifier(start));
            }
            let mut text = String::with_capacity(self.at - start);
            for index in start..self.at {
                text.push(self.bytes[index] as char);
            }
            if prerelease && self.at - start > 1 && self.bytes[start] == b'0' && is_numeric(text.as_str()) {
                return Err(Error::LeadingZero(start));
            }
            identifiers.push(text);
            if !self.eat(b'.') {
                return Ok(identifiers);
            }
        }
    }

    fn comparator(&mut self) -> Result<Comparator, Error> {
        let op = if self.eat(b'=') {
            Op::Exact
        } else if self.eat(b'>') {
            if self.eat(b'=') { Op::GreaterEq } else { Op::Greater }
        } else if self.eat(b'<') {
            if self.eat(b'=') { Op::LessEq } else { Op::Less }
        } else if self.eat(b'~') {
            Op::Tilde
        } else if self.eat(b'^') {
            Op::Caret
        } else {
            Op::Caret
        };
        self.spaces();
        let major = self.number()?;
        let mut minor = None;
        let mut patch = None;
        let mut pre = Vec::new();
        if self.eat(b'.') {
            minor = Some(self.number()?);
            if self.eat(b'.') {
                patch = Some(self.number()?);
                if self.eat(b'-') {
                    pre = self.identifiers(true)?;
                }
            }
        }
        Ok(Comparator { op, major, minor, patch, pre })
    }
}

#[cfg(test)]
mod tests;
