#![cfg(test)]
#![expect(unused_mut)]

use super::{Lexer, TextSize, scan_json_string, scan_json_string_swar};
use biome_json_syntax::JsonSyntaxKind::{self, EOF};
use quickcheck_macros::quickcheck;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

// Assert the result of lexing a piece of source code,
// and make sure the tokens yielded are fully lossless and the source can be reconstructed from only the tokens
macro_rules! assert_lex {
    ($src:expr, $($kind:ident:$len:expr $(,)?)*) => {{
        let mut lexer = Lexer::from_str($src);
        let mut idx = 0;
        let mut tok_idx = TextSize::default();

        let mut new_str = String::with_capacity($src.len());
        let tokens: Vec<_> = lexer.collect();

        $(
            assert_eq!(
                tokens[idx].kind,
                biome_json_syntax::JsonSyntaxKind::$kind,
                "expected token kind {}, but found {:?}",
                stringify!($kind),
                tokens[idx].kind,
            );

            assert_eq!(
                tokens[idx].range.len(),
                TextSize::from($len),
                "expected token length of {}, but found {:?} for token {:?}",
                $len,
                tokens[idx].range.len(),
                tokens[idx].kind,
            );

            new_str.push_str(&$src[tokens[idx].range]);
            tok_idx += tokens[idx].range.len();

            idx += 1;
        )*

        if idx < tokens.len() {
            panic!(
                "expected {} tokens but lexer returned {}, first unexpected token is '{:?}'",
                idx,
                tokens.len(),
                tokens[idx].kind
            );
        } else {
            assert_eq!(idx, tokens.len());
        }

        assert_eq!($src, new_str, "Failed to reconstruct input");
    }};
}

// This is for testing if the lexer is truly lossless
// It parses random strings and puts them back together with the produced tokens and compares
#[quickcheck]
fn losslessness(string: String) -> bool {
    // using an mpsc channel allows us to spawn a thread and spawn the lexer there, then if
    // it takes more than 2 seconds we panic because it is 100% infinite recursion
    let cloned = string.clone();
    let (sender, receiver) = channel();
    thread::spawn(move || {
        let mut lexer = Lexer::from_str(&cloned);
        let tokens: Vec<_> = lexer.map(|token| token.range).collect();

        sender
            .send(tokens)
            .expect("Could not send tokens to receiver");
    });
    let token_ranges = receiver
        .recv_timeout(Duration::from_secs(2))
        .unwrap_or_else(|_| panic!("Lexer is infinitely recursing with this code: ->{string}<-"));

    let mut new_str = String::with_capacity(string.len());
    let mut idx = TextSize::from(0);

    for range in token_ranges {
        new_str.push_str(&string[range]);
        idx += range.len();
    }

    string == new_str
}

#[test]
fn empty() {
    assert_lex! {
        "",
        EOF:0
    }
}

#[test]
fn int() {
    assert_lex! {
        "5098382",
        JSON_NUMBER_LITERAL:7,
        EOF:0
    }
}

#[test]
fn float() {
    assert_lex! {
        "345.893872",
        JSON_NUMBER_LITERAL:10,
        EOF:0
    }
}

#[test]
fn float_invalid() {
    assert_lex! {
        "345.893872.43322",
        ERROR_TOKEN:16,
        EOF:0
    }
}

#[test]
fn negative() {
    assert_lex! {
        "-5098382",
        JSON_NUMBER_LITERAL:8,
        EOF:0
    }
}

#[test]
fn minus_without_number() {
    assert_lex! {
        "-",
        ERROR_TOKEN:1,
        EOF:0
    }
}

#[test]
fn exponent() {
    assert_lex! {
        "-493e+534",
        JSON_NUMBER_LITERAL:9,
        EOF:0
    }

    assert_lex! {
        "-493E-534",
        JSON_NUMBER_LITERAL:9,
        EOF:0
    }
}

#[test]
fn multiple_exponent() {
    assert_lex! {
        "-493e5E3",
        ERROR_TOKEN:8,
        EOF:0
    }

    assert_lex! {
        "-493e4E45",
        ERROR_TOKEN:9,
        EOF:0
    }
}

#[test]
fn array() {
    assert_lex! {
        "[1, 2, 3, 4]",
        L_BRACK:1,
        JSON_NUMBER_LITERAL:1,
        COMMA:1
        WHITESPACE:1,
        JSON_NUMBER_LITERAL:1,
        COMMA:1,
        WHITESPACE:1,
        JSON_NUMBER_LITERAL:1,
        COMMA:1,
        WHITESPACE:1,
        JSON_NUMBER_LITERAL:1,
        R_BRACK:1,
        EOF:0,
    }
}

#[test]
fn object() {
    assert_lex! {
        r#"{ "key": "value", "other": 4 }"#,
        L_CURLY:1,
        WHITESPACE:1,

        JSON_STRING_LITERAL:5,
        COLON:1,
        WHITESPACE:1,
        JSON_STRING_LITERAL:7,
        COMMA:1,

        WHITESPACE:1,
        JSON_STRING_LITERAL:7,
        COLON:1,
        WHITESPACE:1,
        JSON_NUMBER_LITERAL:1,
        WHITESPACE:1,
        R_CURLY:1,
        EOF:0,
    }
}

#[test]
fn basic_string() {
    assert_lex! {
        r#""A string consisting of ASCII characters only""#,
        JSON_STRING_LITERAL:46,
        EOF:0
    }
}

#[test]
fn single_quote_string() {
    assert_lex! {
        r#"'A string token using single quotes that are not supported in JSON'"#,
        ERROR_TOKEN:67,
        EOF:0
    }
}

#[test]
fn unterminated_string() {
    assert_lex! {
        r#""A string without the closing quote"#,
        ERROR_TOKEN:35,
        EOF:0
    }
}

#[test]
fn simple_escape_sequences() {
    assert_lex! {
        r#""Escaped \t""#,
        JSON_STRING_LITERAL:12,
        EOF:0
    }

    assert_lex! {
        r#""Escaped \"""#,
        JSON_STRING_LITERAL:12,
        EOF:0
    }

    assert_lex! {
        r#""Escaped \\""#,
        JSON_STRING_LITERAL:12,
        EOF:0
    }

    assert_lex! {
        r#""Escaped \/""#,
        JSON_STRING_LITERAL:12,
        EOF:0
    }

    assert_lex! {
        r#""Escaped \b""#,
        JSON_STRING_LITERAL:12,
        EOF:0
    }

    assert_lex! {
        r#""Escaped \f""#,
        JSON_STRING_LITERAL:12,
        EOF:0
    }

    assert_lex! {
        r#""Escaped \n""#,
        JSON_STRING_LITERAL:12,
        EOF:0
    }

    assert_lex! {
        r#""Escaped \r""#,
        JSON_STRING_LITERAL:12,
        EOF:0
    }
}

#[test]
fn unicode_escape() {
    assert_lex! {
        r#""Escaped \u002F""#,
        JSON_STRING_LITERAL:16,
        EOF:0
    }

    assert_lex! {
        r#""Escaped \u002f""#,
        JSON_STRING_LITERAL:16,
        EOF:0
    }
}

#[test]
fn invalid_unicode_escape() {
    assert_lex! {
        r#""Escaped \u0""#,
        ERROR_TOKEN:13,
        EOF:0
    }

    assert_lex! {
        r#""Escaped \u002G""#,
        ERROR_TOKEN:16,
        EOF:0
    }
}

#[test]
fn invalid_escape() {
    assert_lex! {
        r#""\"#,
        ERROR_TOKEN:2,
        EOF:0
    }

    assert_lex! {
        r#""Invalid escape \'""#,
        ERROR_TOKEN:19,
        EOF:0
    }
}

#[test]
fn single_quote_escape_in_single_quote_string() {
    assert_lex! {
        r"'A single \' escape'",
        ERROR_TOKEN:20,
        EOF:0
    }
}

#[test]
fn identifiers() {
    assert_lex! {
        r#"asciiIdentifier"#,
        IDENT:15,
        EOF:0
    }

    assert_lex! {
        r#"with_underscore_here"#,
        IDENT:20,
        EOF:0
    }

    assert_lex! {
        r#"with_unicodeàçᨀ"#,
        IDENT:19,
        EOF:0
    }

    assert_lex! {
        r#"ᨀwith_unicodeàç"#,
        IDENT:19,
        EOF:0
    }
}

#[test]
fn single_line_comments() {
    assert_lex! {
        "//abc
    ",
        COMMENT:5,
        NEWLINE:1,
        WHITESPACE:4,
        EOF:0
    }

    assert_lex! {
        "//a",
        COMMENT:3,
        EOF:0
    }
}

#[test]
fn block_comment() {
    assert_lex! {
        "/*
        */",
        MULTILINE_COMMENT:13,
        EOF:0
    }

    assert_lex! {
        "/* */",
        COMMENT:5,
        EOF:0
    }

    assert_lex! {
        "/* *",
        COMMENT:4,
        EOF:0
    }
}

#[test]
fn keywords() {
    let keywords = vec!["true", "false", "null"];

    for keyword in keywords {
        let kind = JsonSyntaxKind::from_keyword(keyword).expect(
            "Expected `JsonSyntaxKind::from_keyword` to return a kind for keyword {keyword}.",
        );

        let mut lexer = Lexer::from_str(keyword);
        let current = lexer.next_token().expect("To have lexed keyword");

        assert_eq!(
            current.kind, kind,
            "Expected token '{keyword}' to be of kind {:?} but is {:?}.",
            kind, current.kind
        );

        assert_eq!(
            current.range.len(),
            TextSize::from(keyword.len() as u32),
            "Expected lexed keyword to be of len {} but has length {:?}",
            keyword.len(),
            current.range.len()
        );

        assert_eq!(lexer.next_token().expect("Expected EOF token").kind, EOF);
    }
}

#[test]
fn scan_json_string_matches_scalar_reference() {
    fn ref_scan_json(bytes: &[u8], quote: u8) -> usize {
        for (i, &b) in bytes.iter().enumerate() {
            if b < 0x20 || b == quote || b == b'\\' {
                return i;
            }
        }
        bytes.len()
    }

    let mut buf = [b'a'; 80];
    for len in 0..=buf.len() {
        for quote in *b"\"'" {
            for fill in [b'a', b' ', 0x7f, 0x80, 0xc3, 0xe2, 0xf0, 0xff] {
                buf[..len].fill(fill);
                let slice = &buf[..len];
                let expected = ref_scan_json(slice, quote);
                assert_eq!(scan_json_string(slice, quote), expected);
                assert_eq!(scan_json_string_swar(slice, quote), expected);
            }
        }
    }

    let mut probe = [b'x'; 65];
    for quote in *b"\"'" {
        for pos in 0..probe.len() {
            for byte in 0u8..=u8::MAX {
                probe.fill(b'x');
                probe[pos] = byte;
                let expected = ref_scan_json(&probe, quote);
                assert_eq!(
                    scan_json_string(&probe, quote),
                    expected,
                    "quote={quote:#x} pos={pos} byte={byte:#x}"
                );
                assert_eq!(
                    scan_json_string_swar(&probe, quote),
                    expected,
                    "swar quote={quote:#x} pos={pos} byte={byte:#x}"
                );
            }
        }
    }

    // Multiple stop bytes in the same chunk must always return the earliest offset.
    for align in 0..16 {
        for first in [0usize, 1, 6, 7, 8, 14, 15, 16, 17, 31] {
            for &b1 in &[0x00u8, 0x1f, b'"', b'\\'] {
                for &b2 in &[0x00u8, 0x1f, b'"', b'\\'] {
                    buf.fill(b'm');
                    let p1 = align + first;
                    let p2 = p1 + 1;
                    if p2 < buf.len() {
                        buf[p1] = b1;
                        buf[p2] = b2;
                        let slice = &buf[align..];
                        let expected = ref_scan_json(slice, b'"');
                        assert_eq!(scan_json_string(slice, b'"'), expected);
                        assert_eq!(scan_json_string_swar(slice, b'"'), expected);
                    }
                }
            }
        }
    }
}

#[test]
fn long_json_strings_boundaries_and_errors() {
    // Plain ASCII crossing 16-, 32-, and 64-byte boundaries
    let ascii = format!("\"{}\"", "a".repeat(64));
    assert_lex! {
        ascii.as_str(),
        JSON_STRING_LITERAL:66,
        EOF:0
    }

    // Multi-byte UTF-8 including U+2028, U+2029, U+FEFF, and 4-byte scalar values
    let utf8 = "\"prefix_0123456789abcdef_\u{65e5}\u{672c}\u{8a9e}_\u{1f600}_\u{2028}_\u{2029}_\u{feff}_tail\"";
    assert_lex! {
        utf8,
        JSON_STRING_LITERAL:utf8.len() as u32,
        EOF:0
    }

    // Valid escape after a long chunk
    let escaped = "\"0123456789abcdefghijklmnop\\\"\\\\\\u0041_end_0123456789abcdef\"";
    assert_lex! {
        escaped,
        JSON_STRING_LITERAL:escaped.len() as u32,
        EOF:0
    }

    // Control characters after a long chunk must still produce ERROR_TOKEN and a single diagnostic
    for ctrl in [0x00u8, 0x01, 0x09, 0x1f] {
        let src = format!("\"0123456789abcdefghijklmnop{}\x07tail\"", ctrl as char);
        let mut lexer = Lexer::from_str(&src);
        let tok = lexer.next_token().expect("string token");
        assert_eq!(tok.kind(), JsonSyntaxKind::ERROR_TOKEN);
        assert_eq!(tok.range().len(), TextSize::from(src.len() as u32));
        assert_eq!(lexer.next_token().expect("eof").kind(), EOF);
        let diags = lexer.finish();
        assert_eq!(diags.len(), 1, "expected single diagnostic for ctrl {ctrl:#x}");
    }

    // Unterminated strings at LF, CR, and EOF after a long chunk
    let lf = "\"0123456789abcdefghijklmnop\n\"ok\"";
    assert_lex! {
        lf,
        ERROR_TOKEN:27,
        NEWLINE:1,
        JSON_STRING_LITERAL:4,
        EOF:0
    }

    let cr = "\"0123456789abcdefghijklmnop\r\"ok\"";
    assert_lex! {
        cr,
        ERROR_TOKEN:27,
        NEWLINE:1,
        JSON_STRING_LITERAL:4,
        EOF:0
    }

    let eof = "\"0123456789abcdefghijklmnop";
    assert_lex! {
        eof,
        ERROR_TOKEN:27,
        EOF:0
    }
}
