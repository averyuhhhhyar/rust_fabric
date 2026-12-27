use super::*;
use std::borrow::Cow;

#[test]
fn unchanged_raw_tail_and_absolute_utf8_offsets_survive_backtracking() {
    let source = "   β  -12.5  42";
    let mut input = Input::new(source);
    assert_eq!(input.optional::<i32>().unwrap(), None);
    assert_eq!(input.offset(), 0);
    let word = input.required().unwrap();
    assert_eq!(&source[word.span()], "β");
    assert_eq!(input.remaining(), "  -12.5  42");
    assert_eq!(input.raw(), source);
    assert_eq!(input.optional::<f64>().unwrap(), Some(-12.5));
    assert_eq!(input.parse::<usize>().unwrap(), 42);
    assert!(input.finish().is_ok());
}

#[test]
fn grouping_preserves_nested_nbt_patterns_and_escaped_paths() {
    let mut input = Input::new(
        r#"stone[foo=1,bar=2]{id:"a b",v:[1, 2, {"z":"a\"b"}]} "x y.schem" 'C:\tmp\world' a\ b "#,
    );
    let nbt = input.required().unwrap();
    assert!(matches!(nbt.value(), Cow::Borrowed(_)));
    assert_eq!(
        nbt.value(),
        r#"stone[foo=1,bar=2]{id:"a b",v:[1, 2, {"z":"a\"b"}]}"#
    );
    assert_eq!(input.required().unwrap().value(), "x y.schem");
    assert_eq!(input.required().unwrap().value(), r"C:\tmp\world");
    assert_eq!(input.required().unwrap().value(), "a b");
    assert!(input.finish().is_ok());
    let mut input = Input::new(r#""\\\"ok\"" "" @e[nbt={x:"a b"}]"#);
    assert_eq!(input.required().unwrap().value(), r#"\"ok""#);
    assert_eq!(input.required().unwrap().value(), "");
    assert_eq!(input.required().unwrap().raw(), r#"@e[nbt={x:"a b"}]"#);
}

#[test]
fn flags_preserve_group_order_duplicates_values_and_double_dash() {
    let raw = "x -agm (stone, dirt) -m -1 -.5 -72 -r -- -bad";
    let args = Input::new(raw).flags("agr", "m").unwrap();
    assert_eq!(
        args.flags().iter().map(|f| f.name).collect::<String>(),
        "agmmr"
    );
    assert_eq!(args.flags()[2].value.unwrap().raw(), "(stone, dirt)");
    assert_eq!(args.value('m').unwrap().raw(), "-1");
    assert_eq!(
        args.positionals()
            .iter()
            .map(|v| v.raw())
            .collect::<Vec<_>>(),
        ["x", "-.5", "-72", "-bad"]
    );
    assert!(args.has('a'));
    let args = Input::new("-az -a -foo -")
        .flags_permissive("a", "m")
        .unwrap();
    assert_eq!(args.flags().len(), 1);
    assert_eq!(args.positionals()[0].raw(), "-az");
    assert_eq!(args.positionals()[1].raw(), "-foo");
    assert_eq!(args.positionals()[2].raw(), "-");
}

#[test]
fn errors_report_locations_without_advancing_an_incomplete_word() {
    for (raw, kind) in [
        ("-q", ErrorKind::UnknownFlag('q')),
        ("-m", ErrorKind::MissingFlagValue('m')),
        ("-amr", ErrorKind::MissingFlagValue('m')),
    ] {
        assert_eq!(Input::new(raw).flags("ar", "m").unwrap_err().kind, kind);
    }
    for raw in ["'abc", "(a]", "{[a}", "a\\", "β)"] {
        let mut input = Input::new(raw);
        assert!(input.optional::<String>().is_err());
        assert_eq!(input.offset(), 0);
    }
    let deep = format!("{}x{}", "[".repeat(65), "]".repeat(65));
    let error = Input::new(&deep).read().unwrap_err();
    assert_eq!(
        error,
        ParseError {
            at: 64,
            kind: ErrorKind::TooDeep
        }
    );
}

#[test]
fn completion_tolerates_unfinished_input() {
    for suffix in ["", "😀", "\"open file", "[a b", "a\\ b", "a\\"] {
        let input = format!("  β 🟨  {suffix}");
        let offset = Input::new(&input).completion_start();
        assert_eq!(&input[offset..], suffix);
    }
}

#[test]
fn arbitrary_unicode_input_either_makes_progress_or_returns_a_bounded_error() {
    let alphabet = [
        ' ', '\t', '🍎', '[', '}', '(', 'x', '\\', '\'', '"', ')', '☃', 'a', ']',
    ];
    let mut rng = 4539u32;
    for length in 0..64 {
        for _ in 0..128 {
            let text = (0..length)
                .map(|_| {
                    rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                    alphabet[(rng >> 16) as usize % alphabet.len()]
                })
                .collect::<String>();
            let mut input = Input::new(&text);
            assert!(text.is_char_boundary(input.completion_start()));
            loop {
                let start = input.offset();
                match input.read() {
                    Ok(None) => break,
                    Ok(Some(word)) => {
                        assert!(start < input.offset());
                        assert_eq!(&text[word.span()], word.raw());
                        assert!(!word.raw().is_empty());
                        let _ = word.value();
                    }
                    Err(error) => {
                        assert!(text.is_char_boundary(error.at));
                        assert_eq!(input.offset(), start);
                        break;
                    }
                }
            }
        }
    }
}

#[test]
fn decoding_outer_escapes_never_rewrites_nested_data() {
    for (raw, decoded) in [
        (r#"a\ b{key:"c\\d"}"#, r#"a b{key:"c\\d"}"#),
        (r#"a\ b[foo={k:"x\"}\\y"}]"#, r#"a b[foo={k:"x\"}\\y"}]"#),
        (r#"x\["c\\d"\]\ z"#, r#"x["c\\d"] z"#),
        (r#"\"x\ y\"{a:\}b\\c}"#, r#""x y"{a:\}b\\c}"#),
        (r#""a \"bracket]\" \\ b""#, r#"a "bracket]" \ b"#),
        (r#"pre'c\\d'\ post"#, r#"pre'c\\d' post"#),
    ] {
        let mut input = Input::new(raw);
        let token = input.required().unwrap();
        assert_eq!(token.value(), decoded, "{raw:?}");
        assert_eq!(token.raw(), raw);
        assert!(input.finish().is_ok());
    }
}

#[test]
fn replacements_count_utf16_and_reject_invalid_utf8_boundaries() {
    let input = "😀 β \"path with spaces";
    let words = vec!["\"path with spaces.schem\"".to_owned()];
    let suggestions = Suggestions::word(input, words.clone());
    assert_eq!(&input[suggestions.start()..], "\"path with spaces");
    assert_eq!(suggestions.choices(), words);
    assert_eq!(suggestions.into_java(input).unwrap(), (6, words));
    assert!(Suggestions::replace(1, vec![]).into_java(input).is_err());
    assert!(
        Suggestions::replace(usize::MAX, vec![])
            .into_java(input)
            .is_err()
    );
    assert_eq!(Suggestions::replace(0, vec![]).into_java("").unwrap().0, 1);
}

#[test]
fn unchanged_completions_preserve_spelling_and_utf16_offsets() {
    let raw = "😀 β #air";
    let words = vec!["#air".to_owned(), "#air_only".to_owned()];
    let choices = Suggestions::word(raw, words.clone());
    assert_eq!(choices.clone().into_java(raw).unwrap(), (6, words.clone()));
    assert_eq!(
        choices.including_unchanged().into_java(raw).unwrap(),
        (i32::MIN | 6, words)
    );
    for start in [1, 2, 3, 6, usize::MAX] {
        assert!(
            Suggestions::replace(start, vec![])
                .including_unchanged()
                .into_java(raw)
                .is_err()
        );
    }
    for start in [0, raw.len()] {
        let (tag, _) = Suggestions::replace(start, vec![])
            .including_unchanged()
            .into_java(raw)
            .unwrap();
        assert_eq!(tag >> 30, -2);
        assert_eq!(
            (tag & i32::MAX) as usize,
            raw[..start].encode_utf16().count() + 1
        );
    }
}

#[test]
fn custom_lexers_share_the_group_rules_without_reparsing_decoded_words() {
    let classify = |name| match name {
        'a' | 'λ' => Some(FlagKind::Switch),
        'm' | '株' => Some(FlagKind::Value),
        _ => None,
    };
    assert_eq!(
        FlagWord::parse("-aλ株", classify).unwrap(),
        FlagWord::Group {
            switches: "aλ",
            option: Some('株')
        }
    );
    for plain in ["🪓 λ", "-3", "-.5", r"-a\\m", "-", "-max"] {
        assert_eq!(FlagWord::parse(plain, classify), Ok(FlagWord::Positional));
    }
    assert_eq!(FlagWord::parse("--", classify), Ok(FlagWord::End));
    assert_eq!(
        FlagWord::parse("-λ株a", classify),
        Err(ParseError {
            at: 3,
            kind: ErrorKind::MissingFlagValue('株')
        })
    );
    let args = Input::new(r#"🪓 -λ株 "oak wood" -- -m"#)
        .flags("λ", "株")
        .unwrap();
    assert_eq!(args.flags()[0].at, "🪓 -".len());
    assert_eq!(args.flags()[1].at, "🪓 -λ".len());
    assert_eq!(args.value('株').unwrap().value(), "oak wood");
    assert_eq!(args.positionals()[1].raw(), "-m");
    let error = Input::new("🪓 -λ株a").flags("λ", "株").unwrap_err();
    assert_eq!(error.at, "🪓 -λ".len());
}
