use super::*;

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

fn req(text: &str) -> VersionReq {
    VersionReq::parse(text).unwrap()
}

fn strings(texts: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for index in 0..texts.len() {
        out.push(texts[index].to_string());
    }
    out
}

// Section 11 of semver.org, in order, each with lower precedence than the next.
const PRECEDENCE: [&str; 12] = [
    "1.0.0-alpha", "1.0.0-alpha.1", "1.0.0-alpha.beta", "1.0.0-beta", "1.0.0-beta.2", "1.0.0-beta.11", "1.0.0-rc.1",
    "1.0.0", "2.0.0", "2.1.0", "2.1.1", "3.0.0",
];

#[test]
fn spec_precedence() {
    for i in 0..PRECEDENCE.len() {
        for j in 0..PRECEDENCE.len() {
            let expected = if i < j {
                Ordering::Less
            } else if i > j {
                Ordering::Greater
            } else {
                Ordering::Equal
            };
            assert_eq!(v(PRECEDENCE[i]).cmp_precedence(&v(PRECEDENCE[j])), expected);
        }
    }
    let mut shuffled = vec![v("2.1.1"), v("1.0.0-beta.11"), v("1.0.0"), v("1.0.0-alpha.beta"), v("1.0.0-alpha")];
    shuffled.sort_by(|a, b| a.cmp_precedence(b));
    let printed: Vec<String> = shuffled.iter().map(|version| version.to_string()).collect();
    assert_eq!(printed, strings(&["1.0.0-alpha", "1.0.0-alpha.beta", "1.0.0-beta.11", "1.0.0", "2.1.1"]));
}

#[test]
fn build_metadata_is_ignored_for_precedence() {
    // Section 10's examples.
    let plain = v("1.0.0");
    for text in ["1.0.0+20130313144700", "1.0.0+21AF26D3----117B344092BD", "1.0.0+001"] {
        assert_eq!(v(text).cmp_precedence(&plain), Ordering::Equal);
        assert!(v(text) != plain);
    }
    assert_eq!(v("1.0.0-beta+exp.sha.5114f85").cmp_precedence(&v("1.0.0-beta")), Ordering::Equal);
    // Numeric identifiers of any length compare as numbers.
    assert_eq!(v("1.0.0-99999999999999999999999").cmp_precedence(&v("1.0.0-100000000000000000000000")), Ordering::Less);
    assert_eq!(v("1.0.0-9").cmp_precedence(&v("1.0.0-10")), Ordering::Less);
    assert_eq!(v("1.0.0-10").cmp_precedence(&v("1.0.0-9a")), Ordering::Less);
    assert_eq!(v("1.0.0-B").cmp_precedence(&v("1.0.0-a")), Ordering::Less);
}

// The test strings of the regex that semver.org links (regex101.com/r/vkijKf), each checked here against that regex
// with Python's `re`.
const VALID: &[&str] = &[
    "0.0.4",
    "1.2.3",
    "10.20.30",
    "1.1.2-prerelease+meta",
    "1.1.2+meta",
    "1.1.2+meta-valid",
    "1.0.0-alpha",
    "1.0.0-beta",
    "1.0.0-alpha.beta",
    "1.0.0-alpha.beta.1",
    "1.0.0-alpha.1",
    "1.0.0-alpha0.valid",
    "1.0.0-alpha.0valid",
    "1.0.0-alpha-a.b-c-somethinglong+build.1-aef.1-its-okay",
    "1.0.0-rc.1+build.1",
    "2.0.0-rc.1+build.123",
    "1.2.3-beta",
    "10.2.3-DEV-SNAPSHOT",
    "1.2.3-SNAPSHOT-123",
    "1.0.0",
    "2.0.0",
    "1.1.7",
    "2.0.0+build.1848",
    "2.0.1-alpha.1227",
    "1.0.0-alpha+beta",
    "1.2.3----RC-SNAPSHOT.12.9.1--.12+788",
    "1.2.3----R-S.12.9.1--.12+meta",
    "1.2.3----RC-SNAPSHOT.12.9.1--.12",
    "1.0.0+0.build.1-rc.10000aaa-kk-0.1",
    "99999999999999999999999.999999999999999999.99999999999999999",
    "1.0.0-0A.is.legal",
];
const INVALID: &[&str] = &[
    "1",
    "1.2",
    "1.2.3-0123",
    "1.2.3-0123.0123",
    "1.1.2+.123",
    "+invalid",
    "-invalid",
    "-invalid+invalid",
    "-invalid.01",
    "alpha",
    "alpha.beta",
    "alpha.beta.1",
    "alpha.1",
    "alpha+beta",
    "alpha_beta",
    "alpha.",
    "alpha..",
    "beta",
    "1.0.0-alpha_beta",
    "-alpha.",
    "1.0.0-alpha..",
    "1.0.0-alpha..1",
    "1.0.0-alpha...1",
    "1.0.0-alpha....1",
    "1.0.0-alpha.....1",
    "1.0.0-alpha......1",
    "1.0.0-alpha.......1",
    "01.1.1",
    "1.01.1",
    "1.1.01",
    "1.2",
    "1.2.3.DEV",
    "1.2-SNAPSHOT",
    "1.2.31.2.3----RC-SNAPSHOT.12.09.1--..12+788",
    "1.2-RC-SNAPSHOT",
    "-1.0.3-gamma+b7718",
    "+justmeta",
    "9.8.7+meta+meta",
    "9.8.7-whatever+meta+meta",
    "99999999999999999999999.999999999999999999.99999999999999999----RC-SNAPSHOT.12.09.1--------------------------------..12",
];

#[test]
fn spec_valid_strings() {
    for text in VALID {
        if text.starts_with("99999999999999999999999") {
            // Valid by the grammar, but larger than u64.
            assert_eq!(Version::parse(text), Err(Error::Overflow(0)));
            continue;
        }
        let version = Version::parse(text).unwrap();
        assert_eq!(version.to_string(), *text);
    }
    let version = v("1.0.0-alpha-a.b-c-somethinglong+build.1-aef.1-its-okay");
    assert_eq!((version.major, version.minor, version.patch), (1, 0, 0));
    assert_eq!(version.pre, strings(&["alpha-a", "b-c-somethinglong"]));
    assert_eq!(version.build, strings(&["build", "1-aef", "1-its-okay"]));
}

#[test]
fn spec_invalid_strings() {
    for text in INVALID {
        assert!(Version::parse(text).is_err(), "{}", text);
    }
}

#[test]
fn edge_cases() {
    // (text, whether the spec's regex accepts it).
    let cases = [
        ("1.2.3-", false), ("1.2.3+", false), ("1.2.3-a.", false), ("1.2.3+a..b", false), ("1.2.3+01", true),
        ("1.2.3-01a", true), ("1.2.3-0", true), ("v1.2.3", false), (" 1.2.3", false), ("1.2.3 ", false),
        ("1.2.3-é", false), ("0.0.0", true), ("1.2.3-00", false), ("18446744073709551615.0.0", true), ("", false),
    ];
    for (text, valid) in cases {
        assert_eq!(Version::parse(text).is_ok(), valid, "{}", text);
    }
    assert_eq!(Version::parse("18446744073709551616.0.0"), Err(Error::Overflow(0)));
    assert_eq!(Version::parse("1.02.3"), Err(Error::LeadingZero(2)));
    assert_eq!(Version::parse("1.2.3-a.01"), Err(Error::LeadingZero(8)));
    assert_eq!(Version::parse("1.2.3-a..b"), Err(Error::EmptyIdentifier(8)));
    assert_eq!(Version::parse("1.2"), Err(Error::Unexpected(3)));
    assert_eq!(Version::parse("1.2.3.4"), Err(Error::Unexpected(5)));
    assert_eq!(Error::LeadingZero(2).to_string(), "number with a leading zero at byte 2");
    assert_eq!(Version::new(1, 2, 3), v("1.2.3"));
}

// Every release from 0.0.0 to 3.4.5.
fn grid() -> Vec<Version> {
    let mut all = Vec::new();
    for major in 0..4 {
        for minor in 0..5 {
            for patch in 0..6 {
                all.push(Version::new(major, minor, patch));
            }
        }
    }
    all
}

fn same_on_grid(short: &str, expanded: &str) {
    let a = req(short);
    let b = req(expanded);
    for version in grid() {
        assert_eq!(a.matches(&version), b.matches(&version), "{} vs {} at {}", short, expanded, version);
    }
}

// The tables in Cargo's "Specifying Dependencies" (doc.rust-lang.org/cargo/reference/specifying-dependencies.html).
#[test]
fn caret_as_cargo_documents() {
    let table = [
        ("^1.2.3", ">=1.2.3, <2.0.0"), ("^1.2", ">=1.2.0, <2.0.0"), ("^1", ">=1.0.0, <2.0.0"),
        ("^0.2.3", ">=0.2.3, <0.3.0"), ("^0.2", ">=0.2.0, <0.3.0"), ("^0.0.3", ">=0.0.3, <0.0.4"),
        ("^0.0", ">=0.0.0, <0.1.0"), ("^0", ">=0.0.0, <1.0.0"),
    ];
    for (short, expanded) in table {
        same_on_grid(short, expanded);
        // With no operator, a version means the same as with `^`.
        same_on_grid(&short[1..], expanded);
    }
    let r = req("^1.2.3");
    assert!(r.matches(&v("1.2.3")) && r.matches(&v("1.9.0")) && r.matches(&v("1.2.3+build")));
    assert!(!r.matches(&v("1.2.2")) && !r.matches(&v("2.0.0")) && !r.matches(&v("0.9.0")));
    let r = req("^0.0.3");
    assert!(r.matches(&v("0.0.3")) && !r.matches(&v("0.0.4")) && !r.matches(&v("0.1.0")));
}

#[test]
fn tilde_as_cargo_documents() {
    for (short, expanded) in [("~1.2.3", ">=1.2.3, <1.3.0"), ("~1.2", ">=1.2.0, <1.3.0"), ("~1", ">=1.0.0, <2.0.0")] {
        same_on_grid(short, expanded);
    }
    let r = req("~1.2.3");
    assert!(r.matches(&v("1.2.9")) && !r.matches(&v("1.3.0")) && !r.matches(&v("1.2.2")));
    let r = req("~0.2");
    assert!(r.matches(&v("0.2.7")) && !r.matches(&v("0.3.0")));
}

#[test]
fn comparison_operators() {
    // A missing minor or patch is a wildcard, as in Cargo: `>1.2` means `>=1.3.0`, `<=1.2` means `<1.3.0`.
    let table = [
        ("=1.2.3", ">=1.2.3, <=1.2.3"), ("=1.2", ">=1.2.0, <1.3.0"), ("=1", ">=1.0.0, <2.0.0"), (">1.2.3", ">=1.2.4"),
        (">1.2", ">=1.3.0"), (">1", ">=2.0.0"), ("<=1.2.3", "<1.2.4"), ("<=1.2", "<1.3.0"), ("<=1", "<2.0.0"),
        ("<1.2", "<1.2.0"), ("<1", "<1.0.0"), (">=1.2", ">=1.2.0"), (">=1", ">=1.0.0"),
    ];
    for (short, expanded) in table {
        same_on_grid(short, expanded);
    }
    // Cargo's own examples, with spaces.
    assert!(req(">= 1.2.0").matches(&v("1.2.0")) && !req(">= 1.2.0").matches(&v("1.1.9")));
    assert!(req("> 1").matches(&v("2.0.0")) && !req("> 1").matches(&v("1.9.9")));
    assert!(req("< 2").matches(&v("1.9.9")) && !req("< 2").matches(&v("2.0.0")));
    assert!(req("= 1.2.3").matches(&v("1.2.3")) && !req("= 1.2.3").matches(&v("1.2.4")));
    let range = req(">= 1.2, < 1.5");
    assert!(range.matches(&v("1.2.0")) && range.matches(&v("1.4.9")));
    assert!(!range.matches(&v("1.5.0")) && !range.matches(&v("1.1.0")));
}

#[test]
fn prereleases_need_a_matching_comparator() {
    let r = req(">=1.2.3-alpha.1");
    assert!(r.matches(&v("1.2.3-alpha.1")) && r.matches(&v("1.2.3-beta")) && r.matches(&v("1.2.3")));
    assert!(r.matches(&v("1.3.0")) && !r.matches(&v("1.2.3-alpha.0")) && !r.matches(&v("1.3.0-beta")));
    assert!(!req("^1.2.3").matches(&v("1.2.4-alpha")));
    assert!(!req("<1.2.3").matches(&v("1.2.3-alpha")));
    assert!(req("<1.2.3-beta, >=1.2.3-alpha").matches(&v("1.2.3-alpha.7")));
    assert!(req("~1.2.3-beta").matches(&v("1.2.3-beta.2")) && !req("~1.2.3-beta").matches(&v("1.2.3-alpha")));
    assert!(req("=1.2.3-rc.1").matches(&v("1.2.3-rc.1+build")) && !req("=1.2.3-rc.1").matches(&v("1.2.3")));
}

#[test]
fn requirement_errors_and_display() {
    assert_eq!(VersionReq::parse(""), Err(Error::Empty(0)));
    assert_eq!(VersionReq::parse(">=1, "), Err(Error::Empty(5)));
    assert_eq!(VersionReq::parse(",1"), Err(Error::Empty(0)));
    assert_eq!(VersionReq::parse(">=x"), Err(Error::Unexpected(2)));
    assert_eq!(VersionReq::parse("1.2-beta"), Err(Error::Unexpected(3)));
    assert_eq!(VersionReq::parse("1.2.3+build"), Err(Error::Unexpected(5)));
    assert_eq!(VersionReq::parse("*"), Err(Error::Unexpected(0)));
    assert_eq!(VersionReq::parse("01.2"), Err(Error::LeadingZero(0)));
    assert_eq!(VersionReq::parse(">=1 <2"), Err(Error::Unexpected(4)));
    assert_eq!(req(" >= 1.2 ,<2.0.0-rc.1,~0 ").to_string(), ">=1.2, <2.0.0-rc.1, ~0");
    assert_eq!(req("1.2").to_string(), "^1.2");
    assert_eq!(req("1.2.3").comparators[0], Comparator { op: Op::Caret, major: 1, minor: Some(2), patch: Some(3), pre: Vec::new() });
}
