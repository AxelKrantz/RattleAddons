use super::*;

fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        out.push(word.to_string());
    }
    out
}

fn copy() -> Parser {
    Parser::new("copy")
        .about("Copies a file.")
        .flag("verbose", Some('v'), "Print each step")
        .flag("force", Some('f'), "Overwrite")
        .flag("dry-run", None, "Change nothing")
        .option("mode", Some('m'), "MODE", "Permissions of the copy")
        .option("exclude", None, "GLOB", "Skip these")
        .positional("from", "File to copy")
        .positional("to", "Where to put it")
}

fn parse(parser: &Parser, text: &str) -> Result<Matches, ArgError> {
    let all = words(text);
    parser.parse(all.as_slice())
}

#[test]
fn plain_positionals() {
    let found = parse(&copy(), "a b").unwrap();
    assert_eq!(found.positional("from"), "a");
    assert_eq!(found.positional("to"), "b");
    assert!(!found.flag("verbose"));
    assert_eq!(found.value("mode"), None);
    assert!(found.values("exclude").is_empty());
    assert!(found.rest().is_empty());
}

#[test]
fn long_and_short_flags() {
    let found = parse(&copy(), "--verbose a -f b --dry-run").unwrap();
    assert!(found.flag("verbose"));
    assert!(found.flag("force"));
    assert!(found.flag("dry-run"));
    assert_eq!(found.positional("from"), "a");
    assert_eq!(found.positional("to"), "b");
}

#[test]
fn flags_count() {
    let found = parse(&copy(), "-vvv a -v b --verbose").unwrap();
    assert_eq!(found.count("verbose"), 5);
    assert_eq!(found.count("force"), 0);
}

#[test]
fn option_value_forms() {
    for text in ["--mode 644 a b", "--mode=644 a b", "-m 644 a b", "-m644 a b", "a -m 644 b", "a b --mode=644"] {
        let found = parse(&copy(), text).unwrap();
        assert_eq!(found.value("mode"), Some("644"));
        assert_eq!(found.positional("from"), "a");
        assert_eq!(found.positional("to"), "b");
    }
}

#[test]
fn values_may_look_like_options() {
    let found = parse(&copy(), "--mode -v a b").unwrap();
    assert_eq!(found.value("mode"), Some("-v"));
    assert!(!found.flag("verbose"));
    let found = parse(&copy(), "-m -- a b").unwrap();
    assert_eq!(found.value("mode"), Some("--"));
    let found = parse(&copy(), "--mode= a b").unwrap();
    assert_eq!(found.value("mode"), Some(""));
    let found = parse(&copy(), "--mode=a=b a b").unwrap();
    assert_eq!(found.value("mode"), Some("a=b"));
    // Like getopt, a short option's attached value keeps its `=`.
    let found = parse(&copy(), "-m=7 a b").unwrap();
    assert_eq!(found.value("mode"), Some("=7"));
}

#[test]
fn clusters() {
    let found = parse(&copy(), "-vf a b").unwrap();
    assert!(found.flag("verbose") && found.flag("force"));
    // An option in a cluster takes the rest of it, or the next argument.
    let found = parse(&copy(), "-vfm755 a b").unwrap();
    assert_eq!(found.value("mode"), Some("755"));
    assert!(found.flag("force"));
    let found = parse(&copy(), "-vm 755 a b").unwrap();
    assert_eq!(found.value("mode"), Some("755"));
    let found = parse(&copy(), "-mvf a b").unwrap();
    assert_eq!(found.value("mode"), Some("vf"));
    assert!(!found.flag("verbose"));
}

#[test]
fn repeated_options() {
    let found = parse(&copy(), "--exclude x a --exclude=y b -m 1 -m2").unwrap();
    assert_eq!(found.values("exclude"), ["x".to_string(), "y".to_string()]);
    assert_eq!(found.value("exclude"), Some("y"));
    assert_eq!(found.value("mode"), Some("2"));
    assert_eq!(found.count("exclude"), 2);
}

#[test]
fn double_dash_ends_options() {
    let found = parse(&copy(), "-v -- -f --mode").unwrap();
    assert!(found.flag("verbose"));
    assert!(!found.flag("force"));
    assert_eq!(found.positional("from"), "-f");
    assert_eq!(found.positional("to"), "--mode");
    let found = parse(&copy(), "a -- --").unwrap();
    assert_eq!(found.positional("to"), "--");
}

#[test]
fn lone_dash_is_positional() {
    let found = parse(&copy(), "- b").unwrap();
    assert_eq!(found.positional("from"), "-");
}

#[test]
fn rest_takes_the_remainder() {
    let parser = Parser::new("cat").flag("number", Some('n'), "Number lines").rest("files", "Files to read");
    let found = parse(&parser, "").unwrap();
    assert!(found.rest().is_empty());
    let found = parse(&parser, "a -n b -- -c").unwrap();
    assert!(found.flag("number"));
    assert_eq!(found.rest(), ["a".to_string(), "b".to_string(), "-c".to_string()]);

    let parser = Parser::new("grep").positional("pattern", "What to find").rest("files", "Where");
    let found = parse(&parser, "x y z").unwrap();
    assert_eq!(found.positional("pattern"), "x");
    assert_eq!(found.rest().len(), 2);
    assert_eq!(parse(&parser, ""), Err(ArgError::MissingArgument("pattern".to_string())));
}

#[test]
fn errors() {
    let parser = copy();
    assert_eq!(parse(&parser, "--nope a b"), Err(ArgError::UnknownOption("--nope".to_string())));
    assert_eq!(parse(&parser, "-x a b"), Err(ArgError::UnknownOption("-x".to_string())));
    assert_eq!(parse(&parser, "-vx a b"), Err(ArgError::UnknownOption("-x".to_string())));
    assert_eq!(parse(&parser, "--nope=1 a b"), Err(ArgError::UnknownOption("--nope".to_string())));
    assert_eq!(parse(&parser, "a b --mode"), Err(ArgError::MissingValue("--mode".to_string())));
    assert_eq!(parse(&parser, "a b -m"), Err(ArgError::MissingValue("-m".to_string())));
    assert_eq!(parse(&parser, "a b -vm"), Err(ArgError::MissingValue("-m".to_string())));
    assert_eq!(parse(&parser, "--verbose=yes a b"), Err(ArgError::UnexpectedValue("--verbose".to_string())));
    assert_eq!(parse(&parser, "a"), Err(ArgError::MissingArgument("to".to_string())));
    assert_eq!(parse(&parser, ""), Err(ArgError::MissingArgument("from".to_string())));
    assert_eq!(parse(&parser, "a b c"), Err(ArgError::UnexpectedArgument("c".to_string())));
    assert_eq!(parse(&parser, "--- a b"), Err(ArgError::UnknownOption("---".to_string())));
    // A value that is the last argument isn't taken from nowhere: the option is the error.
    assert_eq!(parse(&parser, "a b --exclude"), Err(ArgError::MissingValue("--exclude".to_string())));
}

#[test]
fn arguments_with_spaces_or_empty() {
    let all = ["".to_string(), "a b".to_string(), "--mode".to_string(), " ".to_string()];
    let found = copy().parse(all.as_slice()).unwrap();
    assert_eq!(found.positional("from"), "");
    assert_eq!(found.positional("to"), "a b");
    assert_eq!(found.value("mode"), Some(" "));
    let all = ["--exclude=".to_string(), "x".to_string(), "-m".to_string(), "".to_string(), "y".to_string()];
    let found = copy().parse(all.as_slice()).unwrap();
    assert_eq!(found.value("exclude"), Some(""));
    assert_eq!(found.value("mode"), Some(""));
    assert_eq!(found.positional("to"), "y");
}

#[test]
fn errors_display() {
    assert_eq!(ArgError::UnknownOption("-x".to_string()).to_string(), "unknown option '-x'");
    assert_eq!(ArgError::MissingValue("--mode".to_string()).to_string(), "option '--mode' needs a value");
    assert_eq!(ArgError::MissingArgument("to".to_string()).to_string(), "missing argument <to>");
}

#[test]
fn help_request() {
    let parser = copy();
    assert_eq!(parse(&parser, "--help"), Err(ArgError::Help));
    assert_eq!(parse(&parser, "a -h"), Err(ArgError::Help));
    assert_eq!(parse(&parser, "-vh"), Err(ArgError::Help));
    // After `--` it is an ordinary argument.
    assert!(parse(&parser, "-- -h b").is_ok());
    // A declared `help` or `-h` is the program's own.
    let parser = Parser::new("p").flag("host", Some('h'), "Host");
    assert!(parse(&parser, "-h").unwrap().flag("host"));
    assert_eq!(parse(&parser, "--help"), Err(ArgError::Help));
    let parser = Parser::new("p").option("help", None, "TOPIC", "Explain");
    assert_eq!(parse(&parser, "--help x").unwrap().value("help"), Some("x"));
    assert_eq!(parse(&parser, "-h"), Err(ArgError::UnknownOption("-h".to_string())));
}

#[test]
fn unicode_shorts_and_values() {
    let parser = Parser::new("p").flag("all", Some('ä'), "All").option("name", Some('n'), "NAME", "Name");
    let found = parse(&parser, "-äänåke").unwrap();
    assert_eq!(found.count("all"), 2);
    assert_eq!(found.value("name"), Some("åke"));
}

#[test]
fn help_text() {
    let expected = "Usage: copy [OPTIONS] <from> <to>

Copies a file.

Arguments:
  <from>                File to copy
  <to>                  Where to put it

Options:
  -v, --verbose         Print each step
  -f, --force           Overwrite
      --dry-run         Change nothing
  -m, --mode <MODE>     Permissions of the copy
      --exclude <GLOB>  Skip these
  -h, --help            Print help
";
    assert_eq!(copy().help(), expected);
    let bare = Parser::new("x").rest("files", "Files").help();
    assert_eq!(bare, "Usage: x [OPTIONS] [files]...\n\nArguments:\n  [files]...  Files\n\nOptions:\n  -h, --help  Print help\n");
}

#[test]
#[should_panic]
fn undeclared_name_panics() {
    let found = parse(&copy(), "a b").unwrap();
    found.flag("verbos");
}

#[test]
#[should_panic]
fn duplicate_long_panics() {
    let _ = Parser::new("p").flag("a", None, "").option("a", None, "X", "");
}

#[test]
#[should_panic]
fn duplicate_short_panics() {
    let _ = Parser::new("p").flag("a", Some('a'), "").flag("b", Some('a'), "");
}

/// Random argument lists built from known pieces always parse to what the pieces say.
#[test]
fn random_lists_agree_with_a_model() {
    let mut seed: u64 = 9;
    let mut round = 0;
    while round < 3000 {
        let mut all: Vec<String> = Vec::new();
        let mut verbose = 0;
        let mut modes: Vec<String> = Vec::new();
        let mut loose: Vec<String> = Vec::new();
        let pieces = 1 + (round % 9);
        let mut piece = 0;
        while piece < pieces {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let pick = (seed >> 33) % 7;
            let tag = format!("{}", (seed >> 40) % 100);
            if pick == 0 {
                all.push("-v".to_string());
                verbose += 1;
            } else if pick == 1 {
                all.push("-vv".to_string());
                verbose += 2;
            } else if pick == 2 {
                all.push(format!("--mode={}", tag));
                modes.push(tag);
            } else if pick == 3 {
                all.push("-m".to_string());
                all.push(format!("-{}", tag));
                modes.push(format!("-{}", tag));
            } else if pick == 4 {
                all.push(format!("-vm{}", tag));
                verbose += 1;
                modes.push(tag);
            } else {
                all.push(format!("p{}", tag));
                loose.push(format!("p{}", tag));
            }
            piece += 1;
        }
        let parser = Parser::new("t").flag("verbose", Some('v'), "").option("mode", Some('m'), "M", "").rest("r", "");
        let found = parser.parse(all.as_slice()).unwrap();
        assert_eq!(found.count("verbose"), verbose);
        assert_eq!(found.values("mode"), modes.as_slice());
        assert_eq!(found.rest(), loose.as_slice());
        round += 1;
    }
}
