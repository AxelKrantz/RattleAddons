//! A small command-line parser: flags, options with values, positional arguments, and help text.
//!
//! ```text
//! let parser = Parser::new("copy")
//!     .about("Copies a file.")
//!     .flag("verbose", Some('v'), "Print each step")
//!     .option("mode", Some('m'), "MODE", "Permissions of the copy")
//!     .positional("from", "File to copy")
//!     .positional("to", "Where to put it");
//! match parser.parse_env() {
//!     Ok(found) => { let loud = found.flag("verbose"); let from = found.positional("from"); .. }
//!     Err(ArgError::Help) => print!("{}", parser.help()),
//!     Err(error) => { eprintln!("{}", error); .. }
//! }
//! ```
//!
//! The rules are getopt's and clap's: `--name`, `--name=value`, `--name value`, `-v`, clusters like `-vx`, `-mVALUE` and
//! `-m VALUE`, and `--` to end options. A lone `-` is a positional argument. An option takes the next argument as its
//! value even if that starts with `-`. Unless you declare `help`, `-h` and `--help` give `Err(ArgError::Help)`.

use std::fmt;

struct Named {
    long: String,
    short: Option<char>,
    /// `None` for a flag, and the value's name in help for an option.
    value_name: Option<String>,
    help: String,
}

struct Positional {
    name: String,
    help: String,
}

/// What to parse: build one with `Parser::new` and the methods that add arguments.
pub struct Parser {
    name: String,
    about: String,
    named: Vec<Named>,
    positionals: Vec<Positional>,
    /// The name of a last positional that takes zero or more arguments, and its help.
    rest: Option<Positional>,
}

/// Why the arguments don't fit the parser. Show it with `{}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArgError {
    /// `-h` or `--help` was given; print `Parser::help`.
    Help,
    /// An option that wasn't declared, as written (`--nope` or `-x`).
    UnknownOption(String),
    /// An option at the end of the arguments, with no value after it.
    MissingValue(String),
    /// `--flag=value` for a flag.
    UnexpectedValue(String),
    /// A declared positional argument that wasn't given.
    MissingArgument(String),
    /// A positional argument beyond those declared.
    UnexpectedArgument(String),
}

impl fmt::Display for ArgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArgError::Help => write!(f, "help was requested"),
            ArgError::UnknownOption(text) => write!(f, "unknown option '{}'", text),
            ArgError::MissingValue(text) => write!(f, "option '{}' needs a value", text),
            ArgError::UnexpectedValue(text) => write!(f, "flag '{}' takes no value", text),
            ArgError::MissingArgument(name) => write!(f, "missing argument <{}>", name),
            ArgError::UnexpectedArgument(text) => write!(f, "unexpected argument '{}'", text),
        }
    }
}

/// The result of a successful parse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Matches {
    longs: Vec<String>,
    counts: Vec<usize>,
    values: Vec<Vec<String>>,
    positional_names: Vec<String>,
    positionals: Vec<String>,
    rest: Vec<String>,
}

impl Parser {
    /// A parser for a program of this name, which help shows.
    pub fn new(name: &str) -> Parser {
        Parser { name: name.to_string(), about: String::new(), named: Vec::new(), positionals: Vec::new(), rest: None }
    }

    /// A sentence for the help text.
    pub fn about(mut self, text: &str) -> Parser {
        self.about = text.to_string();
        self
    }

    fn add_named(mut self, long: &str, short: Option<char>, value_name: Option<String>, help: &str) -> Parser {
        let mut index = 0;
        while index < self.named.len() {
            if self.named[index].long.as_str() == long {
                panic!("the option --{} is declared twice", long);
            }
            if short.is_some() && self.named[index].short == short {
                panic!("the short option of --{} is declared twice", long);
            }
            index += 1;
        }
        if long.is_empty() || long.starts_with('-') || long.contains('=') {
            panic!("bad option name '{}'", long);
        }
        if short == Some('-') {
            panic!("'-' can't be a short option");
        }
        self.named.push(Named { long: long.to_string(), short, value_name, help: help.to_string() });
        self
    }

    /// A flag, `--long` or `-s`, that takes no value. `Matches::count` says how often it was given.
    pub fn flag(self, long: &str, short: Option<char>, help: &str) -> Parser {
        self.add_named(long, short, None, help)
    }

    /// An option that takes a value, given as `--long value`, `--long=value`, `-s value` or `-svalue`.
    /// It may be repeated; `Matches::values` has each value.
    pub fn option(self, long: &str, short: Option<char>, value_name: &str, help: &str) -> Parser {
        self.add_named(long, short, Some(value_name.to_string()), help)
    }

    /// A required positional argument. They are filled in the order that they are declared.
    pub fn positional(mut self, name: &str, help: &str) -> Parser {
        if self.rest.is_some() {
            panic!("positional <{}> is declared after the rest", name);
        }
        self.positionals.push(Positional { name: name.to_string(), help: help.to_string() });
        self
    }

    /// Takes the positional arguments left after the declared ones, zero or more.
    pub fn rest(mut self, name: &str, help: &str) -> Parser {
        self.rest = Some(Positional { name: name.to_string(), help: help.to_string() });
        self
    }

    fn declares(&self, long: &str) -> bool {
        self.find_long(long).is_some()
    }

    fn find_long(&self, long: &str) -> Option<usize> {
        let mut index = 0;
        while index < self.named.len() {
            if self.named[index].long.as_str() == long {
                return Some(index);
            }
            index += 1;
        }
        None
    }

    fn find_short(&self, short: char) -> Option<usize> {
        let mut index = 0;
        while index < self.named.len() {
            if self.named[index].short == Some(short) {
                return Some(index);
            }
            index += 1;
        }
        None
    }

    fn short_help_is_free(&self) -> bool {
        !self.declares("help") && self.find_short('h').is_none()
    }

    /// Parses the program's own arguments, without the program's path.
    pub fn parse_env(&self) -> Result<Matches, ArgError> {
        let mut all = Vec::new();
        let mut first = true;
        for argument in std::env::args() {
            if !first {
                all.push(argument);
            }
            first = false;
        }
        self.parse(all.as_slice())
    }

    /// Parses `arguments`, which don't include the program's path.
    pub fn parse(&self, arguments: &[String]) -> Result<Matches, ArgError> {
        let mut counts = Vec::new();
        let mut values = Vec::new();
        let mut longs = Vec::new();
        for named in self.named.iter() {
            counts.push(0);
            values.push(Vec::new());
            longs.push(named.long.clone());
        }
        let mut loose: Vec<String> = Vec::new();
        let mut only_positionals = false;
        let mut at = 0;
        while at < arguments.len() {
            let argument = arguments[at].as_str();
            at += 1;
            if only_positionals || argument == "-" || !argument.starts_with('-') {
                loose.push(argument.to_string());
            } else if argument == "--" {
                only_positionals = true;
            } else if let Some(body) = argument.strip_prefix("--") {
                let (long, inline) = match body.split_once('=') {
                    Some((long, value)) => (long, Some(value)),
                    None => (body, None),
                };
                let index = match self.find_long(long) {
                    Some(index) => index,
                    None => {
                        if long == "help" && !self.declares("help") {
                            return Err(ArgError::Help);
                        }
                        return Err(ArgError::UnknownOption(format!("--{}", long)));
                    }
                };
                if self.named[index].value_name.is_none() {
                    if inline.is_some() {
                        return Err(ArgError::UnexpectedValue(format!("--{}", long)));
                    }
                    counts[index] += 1;
                } else {
                    let value = match inline {
                        Some(value) => value.to_string(),
                        None => {
                            if at == arguments.len() {
                                return Err(ArgError::MissingValue(format!("--{}", long)));
                            }
                            at += 1;
                            arguments[at - 1].clone()
                        }
                    };
                    counts[index] += 1;
                    values[index].push(value);
                }
            } else {
                // A cluster of short options, after its `-`.
                let cluster = argument.split_at(1).1;
                for (offset, short) in cluster.char_indices() {
                    let index = match self.find_short(short) {
                        Some(index) => index,
                        None => {
                            if short == 'h' && self.short_help_is_free() {
                                return Err(ArgError::Help);
                            }
                            return Err(ArgError::UnknownOption(format!("-{}", short)));
                        }
                    };
                    counts[index] += 1;
                    if self.named[index].value_name.is_some() {
                        let attached = cluster.split_at(offset + short.len_utf8()).1;
                        if !attached.is_empty() {
                            values[index].push(attached.to_string());
                        } else if at < arguments.len() {
                            values[index].push(arguments[at].clone());
                            at += 1;
                        } else {
                            return Err(ArgError::MissingValue(format!("-{}", short)));
                        }
                        break;
                    }
                }
            }
        }

        let mut positional_names = Vec::new();
        let mut positionals = Vec::new();
        let mut rest = Vec::new();
        let mut index = 0;
        for text in loose {
            if index < self.positionals.len() {
                positionals.push(text);
            } else if self.rest.is_some() {
                rest.push(text);
            } else {
                return Err(ArgError::UnexpectedArgument(text));
            }
            index += 1;
        }
        if positionals.len() < self.positionals.len() {
            return Err(ArgError::MissingArgument(self.positionals[positionals.len()].name.clone()));
        }
        for positional in self.positionals.iter() {
            positional_names.push(positional.name.clone());
        }
        Ok(Matches { longs, counts, values, positional_names, positionals, rest })
    }

    /// The usage line, the about text, and a table of the arguments.
    pub fn help(&self) -> String {
        let mut out = String::new();
        out.push_str("Usage: ");
        out.push_str(self.name.as_str());
        out.push_str(" [OPTIONS]");
        for positional in self.positionals.iter() {
            out.push_str(" <");
            out.push_str(positional.name.as_str());
            out.push('>');
        }
        if let Some(rest) = &self.rest {
            out.push_str(" [");
            out.push_str(rest.name.as_str());
            out.push_str("]...");
        }
        out.push('\n');
        if !self.about.is_empty() {
            out.push('\n');
            out.push_str(self.about.as_str());
            out.push('\n');
        }

        let mut rows: Vec<(String, String)> = Vec::new();
        for positional in self.positionals.iter() {
            rows.push((format!("<{}>", positional.name), positional.help.clone()));
        }
        if let Some(rest) = &self.rest {
            rows.push((format!("[{}]...", rest.name), rest.help.clone()));
        }
        let arguments = rows.len();
        for named in self.named.iter() {
            let mut left = String::new();
            match named.short {
                Some(short) => {
                    left.push('-');
                    left.push(short);
                    left.push_str(", ");
                }
                None => left.push_str("    "),
            }
            left.push_str("--");
            left.push_str(named.long.as_str());
            if let Some(value_name) = &named.value_name {
                left.push_str(" <");
                left.push_str(value_name.as_str());
                left.push('>');
            }
            rows.push((left, named.help.clone()));
        }
        if !self.declares("help") {
            let left = if self.find_short('h').is_none() { "-h, --help" } else { "    --help" };
            rows.push((left.to_string(), "Print help".to_string()));
        }

        let mut width = 0;
        for row in rows.iter() {
            let length = row.0.chars().count();
            if length > width {
                width = length;
            }
        }
        let mut index = 0;
        for row in rows.iter() {
            if index == 0 && arguments > 0 {
                out.push_str("\nArguments:\n");
            }
            if index == arguments {
                out.push_str("\nOptions:\n");
            }
            out.push_str("  ");
            out.push_str(row.0.as_str());
            let mut pad = row.0.chars().count();
            while pad < width + 2 {
                out.push(' ');
                pad += 1;
            }
            out.push_str(row.1.as_str());
            out.push('\n');
            index += 1;
        }
        out
    }
}

impl Matches {
    fn index_of(&self, long: &str) -> usize {
        let mut index = 0;
        while index < self.longs.len() {
            if self.longs[index].as_str() == long {
                return index;
            }
            index += 1;
        }
        panic!("--{} isn't declared", long);
    }

    /// Whether the flag or option was given at least once. Panics if it wasn't declared.
    pub fn flag(&self, long: &str) -> bool {
        self.counts[self.index_of(long)] > 0
    }

    /// How often the flag or option was given, as for `-vvv`.
    pub fn count(&self, long: &str) -> usize {
        self.counts[self.index_of(long)]
    }

    /// The last value of an option, if it was given.
    pub fn value(&self, long: &str) -> Option<&str> {
        let values = &self.values[self.index_of(long)];
        match values.last() {
            Some(value) => Some(value.as_str()),
            None => None,
        }
    }

    /// Each value of an option, in order.
    pub fn values(&self, long: &str) -> &[String] {
        self.values[self.index_of(long)].as_slice()
    }

    /// A declared positional argument, which a successful parse always has. Panics if it wasn't declared.
    pub fn positional(&self, name: &str) -> &str {
        let mut index = 0;
        while index < self.positional_names.len() {
            if self.positional_names[index].as_str() == name {
                return self.positionals[index].as_str();
            }
            index += 1;
        }
        panic!("<{}> isn't declared", name);
    }

    /// The positional arguments after the declared ones.
    pub fn rest(&self) -> &[String] {
        self.rest.as_slice()
    }
}

#[cfg(test)]
mod tests;
