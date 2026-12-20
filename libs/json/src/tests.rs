use super::*;

// Made by Python's `json` module, `ensure_ascii=False`: (input, compact output, output indented by 2).
const ORACLE: [(&str, &str, &str); 5] = [
    (
        "{\"name\":\"Ada\",\"tags\":[\"x\",\"y\"],\"n\":null,\"ok\":true,\"no\":false,\"age\":36,\"pi\":3.25,\"neg\":-7}",
        "{\"name\":\"Ada\",\"tags\":[\"x\",\"y\"],\"n\":null,\"ok\":true,\"no\":false,\"age\":36,\"pi\":3.25,\"neg\":-7}",
        "{\n  \"name\": \"Ada\",\n  \"tags\": [\n    \"x\",\n    \"y\"\n  ],\n  \"n\": null,\n  \"ok\": true,\n  \"no\": false,\n  \"age\": 36,\n  \"pi\": 3.25,\n  \"neg\": -7\n}",
    ),
    (
        "[[],{},[[]],{\"a\":{}},[1,[2,[3]]]]",
        "[[],{},[[]],{\"a\":{}},[1,[2,[3]]]]",
        "[\n  [],\n  {},\n  [\n    []\n  ],\n  {\n    \"a\": {}\n  },\n  [\n    1,\n    [\n      2,\n      [\n        3\n      ]\n    ]\n  ]\n]",
    ),
    (
        "\"tab\\there \\\"quoted\\\" back\\\\slash \\u0001 \\u001f \\u00e9 \\ud83d\\ude00 \\/\"",
        "\"tab\\there \\\"quoted\\\" back\\\\slash \\u0001 \\u001f é 😀 /\"",
        "\"tab\\there \\\"quoted\\\" back\\\\slash \\u0001 \\u001f é 😀 /\"",
    ),
    (
        "{\"z\":1,\"a\":2,\"nested\":{\"list\":[true,false,null,\"s\"],\"empty\":[]}}",
        "{\"z\":1,\"a\":2,\"nested\":{\"list\":[true,false,null,\"s\"],\"empty\":[]}}",
        "{\n  \"z\": 1,\n  \"a\": 2,\n  \"nested\": {\n    \"list\": [\n      true,\n      false,\n      null,\n      \"s\"\n    ],\n    \"empty\": []\n  }\n}",
    ),
    (
        "[0,1.5,-2.25,12345678901234567890]",
        "[0,1.5,-2.25,12345678901234567890]",
        "[\n  0,\n  1.5,\n  -2.25,\n  12345678901234567890\n]",
    ),
];

#[test]
fn oracle_documents() {
    for (input, compact, pretty) in ORACLE {
        let value = parse(input).unwrap();
        assert_eq!(value.to_json(), compact);
        assert_eq!(value.to_json_pretty(), pretty);
        assert_eq!(parse(compact), Ok(value.clone()));
        assert_eq!(parse(pretty), Ok(value));
    }
}

// Cases in the style of JSONTestSuite (github.com/nst/JSONTestSuite), written out here. Every `y_` text must parse.
const ACCEPTED: &[&str] = &[
    "[[]   ]", "[\"\"]", "[]", "[\"a\"]", "[false]", "[null, 1, \"1\", {}]", "[null]", "[1\n]", " [1]",
    "[1,null,null,null,2]", "[2] ", "[123e65]", "[0e+1]", "[0e1]", "[ 4]",
    "[-0.000000000000000000000000000000000000000000000000000000000000000000000000000001]\n", "[20e1]", "[-0]",
    "[-123]", "[-1]", "[1E22]", "[1E-2]", "[1E+2]", "[123e45]", "[123.456e78]", "[1e-2]", "[1e+2]", "[123]",
    "[123.456789]", "[100000000000000000000]", "[-9223372036854775809]", "[1.5e999]",
    "{\"asd\":\"sdf\", \"dfg\":\"fgh\"}", "{\"asd\":\"sdf\"}", "{\"a\":\"b\",\"a\":\"c\"}", "{\"a\":\"b\",\"a\":\"b\"}",
    "{}", "{\"\":0}", "{\"foo\\u0000bar\": 42}", "{ \"min\": -1.0e+28, \"max\": 1.0e+28 }",
    "{\"x\":[{\"id\": \"xxx\"}], \"id\": \"xxx\"}", "{\"a\":[]}", "{\"title\":\"\\u041f\\u043e\\u043b\\u0442\\u043e\\u0440\\u0430 \\u0417\\u0435\\u043c\\u043b\\u0435\\u043a\\u043e\\u043f\\u0430\" }",
    "[\"\\u0060\\u012a\\u12AB\"]", "[\"\\uD801\\udc37\"]", "[\"\\ud83d\\ude39\\ud83d\\udc8d\"]",
    "[\"\\\"\\\\\\/\\b\\f\\n\\r\\t\"]", "[\"\\\\u0000\"]", "[\"\\\"\"]", "[\"a/*b*/c/*d//e\"]", "[\"\\\\a\"]",
    "[\"\\u0012\"]", "[\"\\uFFFF\"]", "[\"\\uDBFF\\uDFFF\"]", "[\"new\\u00A0line\"]", "[\"\\u0000\"]", "[\"π\"]",
    "[\"\\uDBFF\\uDFFE\"]", "[\"asd \"]", "\" \"", "[\"\\u2064\"]", "[\"⍂㈴⍂\"]", "[\"\\u005C\"]", "[\"€𝄞\"]",
    "[\"\u{7f}\"]", "\"asd\"", "false", "null", "42", "-0.1", "true", " [] ", "[1]\r\n\t ", "\"\u{2028}\u{2029}\"",
    "{\"a\":{\"b\":{\"c\":[1,{\"d\":[]}]}}}",
];

#[test]
fn accepts_valid_documents() {
    let mut index = 0;
    while index < ACCEPTED.len() {
        let text = ACCEPTED[index];
        index += 1;
        match parse(text) {
            Ok(value) => {
                // What it prints parses to the same value, and prints the same again.
                let printed = value.to_json();
                assert_eq!(parse(printed.as_str()), Ok(value.clone()));
                assert_eq!(parse(printed.as_str()).unwrap().to_json(), printed);
                assert_eq!(parse(value.to_json_pretty().as_str()), Ok(value));
            }
            Err(error) => panic!("refused {:?}: {}", text, error),
        }
    }
}

// Every `n_` text must be refused.
const REFUSED: &[&str] = &[
    // Arrays.
    "[1 true]", "[a\u{e5}]", "[\"\": 1]", "[\"\"],", "[,1]", "[1,,2]", "[\"x\",,]", "[\"x\"]]", "[\"\",]", "[\"x\"",
    "[x", "[3[4]]", "[1:2]", "[,]", "[-]", "[   , \"\"]", "[\"a\",\n4\n,1,", "[1,]", "[1,,]", "[\"\u{b}a\"\\f\"]",
    "[*]", "[\"\"", "[1,", "[1,\n1\n,1", "[{}", "[\"a\"\u{c}]", "[\u{c}]", "[\u{a0}1]", "[\u{2060}]", "[\u{0}]",
    // Numbers.
    "[++1234]", "[+1]", "[+Inf]", "[-01]", "[-1.0.]", "[-2.]", "[-NaN]", "[.-1]", "[.2e-3]", "[0.1.2]", "[0.3e+]",
    "[0.3e]", "[0.e1]", "[0E+]", "[0E]", "[0e+]", "[0e]", "[1.0e+]", "[1.0e-]", "[1.0e]", "[1 000.0]", "[1eE2]",
    "[2.e+3]", "[2.e-3]", "[2.e3]", "[9.e+]", "[Inf]", "[NaN]", "[\u{ff11}]", "[1+2]", "[0x1]", "[0x42]",
    "[Infinity]", "[0e+-1]", "[-123.123foo]", "[123\u{e5}]", "[1e1\u{e5}]", "[012]", "[-foo]", "[- 1]", "[-012]",
    "[.123]", "[1.]", "[-Infinity]", "[1ea]", "[1.5e]", "[00]", "[-]",
    // Objects.
    "{\"x\", null}", "{\"x\"::\"b\"}", "{\u{1f1e8}\u{1f1ed}}", "{\"a\" b}", "{key: 'value'}", "{\"a\":\"a\" 123}",
    "{\"a\" \"b\"}", "{:\"b\"}", "{\"a\":}", "{\"a\"", "{1:1}", "{9999E9999:1}", "{null:null,null:null}",
    "{\"id\":0,,,,,}", "{'a':0}", "{\"id\":0,}", "{\"a\":\"b\"}/**/", "{\"a\":\"b\"}//", "{\"a\":\"b\"}/",
    "{\"a\":\"b\",,\"c\":\"d\"}", "{a: \"b\"}", "{\"a\":\"a", "{ \"foo\" : \"bar\", \"a\" }", "{\"a\":\"b\"}#",
    "{\"a\":true} \"x\"", "{\"a", "{\"a\":\"b\"", "{]", "{,}",
    // Strings.
    "[\"\\uD800\\\"]", "[\"\\uD800\\u\"]", "[\"\\uD800\\u1\"]", "[\"\\uD800\\u1x\"]", "[\u{e9}]", "[\"\u{0}\"]",
    "[\"\\x00\"]", "[\"\\u00A\"]", "[\"\\ud834\\udd\"]", "[\"\\uqqqq\"]", "[\\u0020\"asd\"]", "[\\n]", "\"",
    "['single quote']", "abc", "[\"\\", "\"\\UA66D\"", "\"\t\"", "\"new\nline\"", "[\"\\a\"]",
    "[\"\\\u{1f300}\"]", "\"\u{1}\"", "\"\u{1f}\"",
    // Structure.
    "", " ", "<.>", "[<null>]", "[1]x", "[1]]", "aå", "[True]", "1]", "{\"x\": true,", "[][]", "]", "\u{feff}{}", "[",
    "{", "nul", "tru", "fals", "nulll", "truth", "2@", "}", "*", "\u{0}",
];

#[test]
fn refuses_invalid_documents() {
    let mut index = 0;
    while index < REFUSED.len() {
        let text = REFUSED[index];
        index += 1;
        if let Ok(value) = parse(text) {
            panic!("accepted {:?} as {}", text, value);
        }
    }
}

// JSONTestSuite's `i_` cases leave these to the parser. These are this one's choices.
#[test]
fn implementation_defined_choices() {
    // A lone surrogate is refused, since a Rust `String` can't hold one.
    assert_eq!(parse("[\"\\uDADA\"]").unwrap_err().reason, Reason::InvalidUnicodeEscape);
    assert_eq!(parse("[\"\\uDFAA\"]").unwrap_err().reason, Reason::InvalidUnicodeEscape);
    assert_eq!(parse("[\"\\uD800\\uD800\"]").unwrap_err().reason, Reason::InvalidUnicodeEscape);
    assert_eq!(parse("{\"\\uDFAA\":0}").unwrap_err().reason, Reason::InvalidUnicodeEscape);
    // Huge numbers are kept; reading them as f64 says `None` if they overflow.
    let big = parse("[1.5e999]").unwrap();
    assert_eq!(big.at(0).unwrap().as_f64(), None);
    assert_eq!(big.to_json(), "[1.5e999]");
    let tiny = parse("[1e-999]").unwrap();
    assert_eq!(tiny.at(0).unwrap().as_f64(), Some(0.0));
    // A byte order mark is refused.
    assert_eq!(parse("\u{feff}[]").unwrap_err().reason, Reason::UnexpectedByte(0xef));
}

#[test]
fn error_reasons_and_offsets() {
    assert_eq!(parse(""), Err(ParseError { reason: Reason::UnexpectedEnd, offset: 0 }));
    assert_eq!(parse("[1,"), Err(ParseError { reason: Reason::UnexpectedEnd, offset: 3 }));
    assert_eq!(parse("[1 2]"), Err(ParseError { reason: Reason::UnexpectedByte(b'2'), offset: 3 }));
    assert_eq!(parse("01"), Err(ParseError { reason: Reason::InvalidNumber, offset: 1 }));
    assert_eq!(parse("1."), Err(ParseError { reason: Reason::InvalidNumber, offset: 2 }));
    assert_eq!(parse("-"), Err(ParseError { reason: Reason::InvalidNumber, offset: 1 }));
    assert_eq!(parse("\"a\\qb\""), Err(ParseError { reason: Reason::InvalidEscape, offset: 3 }));
    assert_eq!(parse("\"ab\\u12G4\""), Err(ParseError { reason: Reason::InvalidUnicodeEscape, offset: 7 }));
    assert_eq!(parse("\"x\\uDC00\""), Err(ParseError { reason: Reason::InvalidUnicodeEscape, offset: 2 }));
    assert_eq!(parse("\"a\nb\""), Err(ParseError { reason: Reason::ControlCharacter, offset: 2 }));
    assert_eq!(parse("{} x"), Err(ParseError { reason: Reason::TrailingCharacters, offset: 3 }));
    assert_eq!(parse("tru"), Err(ParseError { reason: Reason::UnexpectedEnd, offset: 3 }));
    assert_eq!(parse("trUe"), Err(ParseError { reason: Reason::UnexpectedByte(b'U'), offset: 2 }));
    assert_eq!(parse("[1,2]").unwrap().to_json(), "[1,2]");
    assert_eq!(
        ParseError { reason: Reason::TrailingCharacters, offset: 3 }.to_string(),
        "trailing characters at byte 3"
    );
}

fn nested(depth: usize, open: &str, close: &str) -> String {
    let mut text = String::new();
    let mut index = 0;
    while index < depth {
        text.push_str(open);
        index += 1;
    }
    text.push('1');
    index = 0;
    while index < depth {
        text.push_str(close);
        index += 1;
    }
    text
}

#[test]
fn nesting_limit() {
    assert!(parse(nested(128, "[", "]").as_str()).is_ok());
    assert_eq!(parse(nested(129, "[", "]").as_str()).unwrap_err().reason, Reason::TooDeep);
    assert_eq!(parse(nested(129, "[", "]").as_str()).unwrap_err().offset, 128);
    assert!(parse(nested(128, "{\"a\":", "}").as_str()).is_ok());
    assert_eq!(parse(nested(129, "{\"a\":", "}").as_str()).unwrap_err().reason, Reason::TooDeep);
    assert!(parse(nested(64, "[{\"k\":", "}]").as_str()).is_ok());
    assert_eq!(parse(nested(65, "[{\"k\":", "}]").as_str()).unwrap_err().reason, Reason::TooDeep);
    // JSONTestSuite's n_structure_100000_opening_arrays, and 500 closed ones.
    assert_eq!(parse(nested(100000, "[", "").as_str()).unwrap_err().reason, Reason::TooDeep);
    assert_eq!(parse(nested(500, "[", "]").as_str()).unwrap_err().reason, Reason::TooDeep);
    // Siblings don't add up.
    let mut wide = String::from("[");
    let mut index = 0;
    while index < 1000 {
        wide.push_str(nested(100, "[", "]").as_str());
        wide.push(',');
        index += 1;
    }
    wide.push_str("1]");
    assert_eq!(parse(wide.as_str()).unwrap().as_array().unwrap().len(), 1001);
    // Other limits.
    assert_eq!(parse_with_max_depth("1", 0), Ok(Value::Number(Number::from_i64(1))));
    assert_eq!(parse_with_max_depth("[]", 0).unwrap_err().reason, Reason::TooDeep);
    assert!(parse_with_max_depth(nested(1000, "[", "]").as_str(), 1000).is_ok());
}

#[test]
fn accessors() {
    let value = parse("{\"a\":1,\"b\":[true,null,\"s\",-2.5],\"a\":18446744073709551615,\"o\":{}}").unwrap();
    assert_eq!(value.get("a").unwrap().as_u64(), Some(18446744073709551615));
    assert_eq!(value.get("a").unwrap().as_i64(), None);
    assert_eq!(value.get("missing"), None);
    let list = value.get("b").unwrap();
    assert_eq!(list.at(0).unwrap().as_bool(), Some(true));
    assert!(list.at(1).unwrap().is_null());
    assert_eq!(list.at(2).unwrap().as_str(), Some("s"));
    assert_eq!(list.at(3).unwrap().as_f64(), Some(-2.5));
    assert_eq!(list.at(3).unwrap().as_i64(), None);
    assert_eq!(list.at(4), None);
    assert_eq!(list.get("a"), None);
    assert_eq!(value.get("o").unwrap().as_object().unwrap().len(), 0);
    assert_eq!(value.as_object().unwrap().len(), 4);
    assert_eq!(parse("-9223372036854775808").unwrap().as_i64(), Some(i64::MIN));
    assert_eq!(parse("1e2").unwrap().as_f64(), Some(100.0));
    assert_eq!(parse("1e2").unwrap().as_i64(), None);
    assert_eq!(parse("\"x\"").unwrap().as_number(), None);
    assert_eq!(parse("7").unwrap().as_number().unwrap().as_str(), "7");
}

#[test]
fn numbers_from_rust() {
    assert_eq!(Number::from_i64(-42).as_str(), "-42");
    assert_eq!(Number::from_u64(u64::MAX).as_str(), "18446744073709551615");
    assert_eq!(Number::from_f64(0.5).unwrap().as_str(), "0.5");
    assert_eq!(Number::from_f64(-0.0).unwrap().as_str(), "-0");
    assert_eq!(Number::from_f64(3.0).unwrap().as_str(), "3");
    assert_eq!(Number::from_f64(f64::NAN), None);
    assert_eq!(Number::from_f64(f64::INFINITY), None);
    assert_eq!(Number::from_f64(f64::NEG_INFINITY), None);
    // Each finite f64 that `{}` prints is valid JSON and reads back as the same f64.
    for x in [0.1, 1e300, 1e-300, f64::MAX, f64::MIN_POSITIVE, 5e-324, -123.456, 0.30000000000000004] {
        let number = Number::from_f64(x).unwrap();
        let value = parse(number.as_str()).unwrap();
        assert_eq!(value.as_f64(), Some(x));
    }
}

#[test]
fn escapes_when_printing() {
    let value = Value::String("q\" b\\ n\n r\r t\t \u{8}\u{c} \u{0}\u{1f}\u{7f} é 😀 /".to_string());
    assert_eq!(value.to_json(), "\"q\\\" b\\\\ n\\n r\\r t\\t \\b\\f \\u0000\\u001f\u{7f} é 😀 /\"");
    assert_eq!(parse(value.to_json().as_str()), Ok(value.clone()));
    assert_eq!(format!("{}", value), value.to_json());
}

#[test]
fn builds_and_prints() {
    let value = Value::Object(vec![
        ("name".to_string(), Value::String("rattle".to_string())),
        ("list".to_string(), Value::Array(vec![Value::Null, Value::Bool(false), Value::Number(Number::from_i64(3))])),
        ("empty".to_string(), Value::Object(Vec::new())),
    ]);
    assert_eq!(value.to_json(), "{\"name\":\"rattle\",\"list\":[null,false,3],\"empty\":{}}");
    assert_eq!(
        value.to_json_pretty(),
        "{\n  \"name\": \"rattle\",\n  \"list\": [\n    null,\n    false,\n    3\n  ],\n  \"empty\": {}\n}"
    );
}

/// A small LCG, so that the property tests are repeatable and need no crate.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % limit
    }

    fn text(&mut self) -> String {
        let pieces = ['a', 'Z', ' ', '"', '\\', '/', '\n', '\t', '\u{0}', '\u{1f}', '\u{7f}', 'é', '€', '😀', '\u{fffd}'];
        let mut out = String::new();
        let length = self.below(8);
        let mut index = 0;
        while index < length {
            out.push(pieces[self.below(pieces.len() as u64) as usize]);
            index += 1;
        }
        out
    }

    fn value(&mut self, depth: usize) -> Value {
        let pick = if depth == 0 { self.below(5) } else { self.below(7) };
        match pick {
            0 => Value::Null,
            1 => Value::Bool(self.below(2) == 0),
            2 => {
                let raw = self.below(1 << 31) as i64 - (1 << 30);
                if self.below(2) == 0 {
                    Value::Number(Number::from_i64(raw))
                } else {
                    Value::Number(Number::from_f64(raw as f64 / 1024.0).unwrap())
                }
            }
            3 | 4 => Value::String(self.text()),
            5 => {
                let mut items = Vec::new();
                let count = self.below(5);
                let mut index = 0;
                while index < count {
                    items.push(self.value(depth - 1));
                    index += 1;
                }
                Value::Array(items)
            }
            _ => {
                let mut members = Vec::new();
                let count = self.below(5);
                let mut index = 0;
                while index < count {
                    members.push((self.text(), self.value(depth - 1)));
                    index += 1;
                }
                Value::Object(members)
            }
        }
    }
}

/// Random trees print to text that parses back to the same tree, compact and indented.
#[test]
fn random_round_trips() {
    let mut random = Random(5);
    let mut round = 0;
    while round < 3000 {
        let value = random.value(5);
        let compact = value.to_json();
        let pretty = value.to_json_pretty();
        assert_eq!(parse(compact.as_str()), Ok(value.clone()));
        assert_eq!(parse(pretty.as_str()), Ok(value.clone()));
        assert!(!compact.contains('\n'));
        round += 1;
    }
}

/// Cutting a valid document anywhere short of its end gives an error, never a panic or a different value.
#[test]
fn every_prefix_of_a_document_is_refused() {
    let text = "{\"a\":[1,-2.5e+3,true,false,null,\"x\\u00e9\\ud83d\\ude00\\n\"],\"b\":{\"c\":{}}}";
    let mut end = 0;
    while end < text.len() {
        let (head, _) = text.split_at(end);
        assert!(parse(head).is_err());
        end += 1;
    }
    assert!(parse(text).is_ok());
}

/// Random texts over JSON's own characters never make the parser panic, and what it accepts round-trips.
#[test]
fn random_texts_never_panic() {
    let pieces = [
        "[", "]", "{", "}", ",", ":", " ", "\"", "\\", "u", "d800", "dc00", "0", "1", "-", ".", "e", "+", "null",
        "true", "a", "é", "\n",
    ];
    let mut random = Random(11);
    let mut accepted = 0;
    let mut round = 0;
    while round < 30000 {
        let mut text = String::new();
        let length = 1 + random.below(10);
        let mut index = 0;
        while index < length {
            text.push_str(pieces[random.below(pieces.len() as u64) as usize]);
            index += 1;
        }
        if let Ok(value) = parse(text.as_str()) {
            assert_eq!(parse(value.to_json().as_str()), Ok(value.clone()));
            accepted += 1;
        }
        round += 1;
    }
    assert!(accepted > 300);
}
