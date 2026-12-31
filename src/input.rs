//! Ingress: the one operand, or stdin, and what a request that is not JSON is told.

use std::io::Read;
use std::path::PathBuf;

use serde_json::Value;

use crate::error::{Error, Reject, StoreError};
use crate::strict_json::{self, Defect};

/// What the shell does about a command's one input (DEC-008).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action<'a> {
    /// Take this operand.
    Operand(&'a str),
    /// Read the whole of stdin.
    Stdin,
    /// Refuse: there is no operand and stdin is an interactive terminal.
    Refuse,
}

/// The pure operand/tty decision, so every branch is testable without a
/// terminal.
///
/// `-` means stdin even on a terminal, because the user asked for it explicitly.
pub fn decide(operand: Option<&str>, stdin_is_terminal: bool) -> Action<'_> {
    match operand {
        Some("-") => Action::Stdin,
        Some(text) => Action::Operand(text),
        None if stdin_is_terminal => Action::Refuse,
        None => Action::Stdin,
    }
}

/// Reads stdin to its end.
///
/// A read that fails is a runtime failure (exit 1); bytes that are not text are
/// invalid input (exit 2).
pub fn read_stdin(reader: &mut dyn Read) -> Result<String, Error> {
    let mut bytes = Vec::new();

    reader
        .read_to_end(&mut bytes)
        .map_err(|source| StoreError::FileSystem {
            step: "read_stdin".into(),
            path: PathBuf::from("<stdin>"),
            source,
        })?;

    String::from_utf8(bytes).map_err(|_| Reject::InputNotUtf8.into())
}

/// Parses one JSON value from `text`, refusing a duplicate key as it is read, and
/// then an integer that would be rounded.
pub fn parse(text: &str) -> Result<Value, Reject> {
    let value = strict_json::parse(text.as_bytes()).map_err(|defect| match defect {
        Defect::DuplicateKey { key } => Reject::DuplicateKey { key },
        Defect::TrailingInput { .. } => Reject::TrailingInput,
        Defect::Malformed { reason } => Reject::MalformedJson { reason },
    })?;

    number_tokens(text).try_for_each(refuse_long_integer)?;

    Ok(value)
}

/// Refuses `token` if it is an integer literal beyond 64 bits, which the JSON parser
/// would round to a float.
///
/// Only a request is held to this: a stored file may hold such a number.
pub fn refuse_long_integer(token: &str) -> Result<(), Reject> {
    let digits = token.strip_prefix('-').unwrap_or(token);
    let is_integer = digits.starts_with(|first| matches!(first, '1'..='9'))
        && digits.bytes().all(|digit| digit.is_ascii_digit());

    if is_integer && token.parse::<i64>().is_err() && token.parse::<u64>().is_err() {
        return Err(Reject::IntegerTooLong {
            integer: token.to_owned(),
        });
    }

    Ok(())
}

/// The runs of number characters outside the strings of `json`, which must be valid
/// JSON. Every number is one whole run; the other runs, such as the `e` of `true`,
/// hold no digit.
fn number_tokens(json: &str) -> impl Iterator<Item = &str> {
    let mut in_string = false;
    let mut escaped = false;

    json.split(move |symbol: char| {
        if escaped {
            escaped = false;
        } else if symbol == '"' {
            in_string = !in_string;
        } else {
            escaped = symbol == '\\';
        }

        in_string || !matches!(symbol, '0'..='9' | '-' | '+' | '.' | 'e' | 'E')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    #[test]
    fn an_operand_is_parsed_directly() {
        assert_eq!(
            decide(Some("{\"id\":\"a\"}"), false),
            Action::Operand("{\"id\":\"a\"}")
        );
    }

    #[test]
    fn an_operand_is_parsed_even_on_a_terminal() {
        assert_eq!(decide(Some("{}"), true), Action::Operand("{}"));
    }

    #[test]
    fn a_dash_reads_stdin() {
        assert_eq!(decide(Some("-"), false), Action::Stdin);
    }

    #[test]
    fn a_dash_reads_stdin_even_on_a_terminal() {
        assert_eq!(decide(Some("-"), true), Action::Stdin);
    }

    #[test]
    fn an_absent_operand_on_a_terminal_is_refused() {
        assert_eq!(decide(None, true), Action::Refuse);
    }

    #[test]
    fn an_absent_operand_on_a_pipe_reads_stdin() {
        assert_eq!(decide(None, false), Action::Stdin);
    }

    #[test]
    fn one_json_value_parses_with_its_types_intact() {
        let value =
            parse("{\"id\":\"a\",\"n\":1,\"f\":1.0,\"b\":true,\"z\":null,\"l\":[1,\"x\",{}]}")
                .expect("the fixture is one JSON value");

        assert_eq!(
            value,
            json!({"id": "a", "n": 1, "f": 1.0, "b": true, "z": null, "l": [1, "x", {}]})
        );
        assert_eq!(
            parse("18446744073709551615").expect("a number"),
            json!(u64::MAX)
        );
        assert_eq!(
            parse("-9223372036854775808").expect("a number"),
            json!(i64::MIN)
        );
        assert_ne!(
            parse("1").expect("a number"),
            parse("1.0").expect("a number")
        );
    }

    #[test]
    fn surrounding_whitespace_is_not_trailing_input() {
        assert_eq!(
            parse(" \n\t{\"id\": \"a\"}\n \t").expect("whitespace around one value"),
            json!({"id": "a"})
        );
    }

    #[test]
    fn a_duplicate_key_at_the_top_level_is_refused_naming_it() {
        assert_eq!(
            parse("{\"id\":\"a\",\"title\":\"first\",\"title\":\"second\"}"),
            Err(Reject::DuplicateKey {
                key: "title".to_owned()
            })
        );
    }

    #[test]
    fn a_duplicate_key_inside_an_array_item_is_refused() {
        assert_eq!(
            parse("[{\"id\":\"a\",\"title\":\"first\",\"title\":\"second\"}]"),
            Err(Reject::DuplicateKey {
                key: "title".to_owned()
            })
        );
    }

    #[test]
    fn a_duplicate_key_inside_an_embedded_object_is_refused() {
        assert_eq!(
            parse("{\"id\":\"a\",\"meta\":{\"k\":1,\"k\":2}}"),
            Err(Reject::DuplicateKey {
                key: "k".to_owned()
            })
        );
    }

    #[test]
    fn distinct_keys_at_distinct_depths_are_not_duplicates() {
        assert!(
            parse("{\"id\":\"a\",\"meta\":{\"id\":\"b\"},\"list\":[{\"id\":\"c\"}]}").is_ok(),
            "the same key in a different object is not a duplicate"
        );
    }

    #[test]
    fn trailing_input_after_the_value_is_refused() {
        for text in ["{\"id\":\"a\"}{}", "{\"id\":\"a\"}x", "{} {}", "[] []"] {
            assert_eq!(parse(text), Err(Reject::TrailingInput), "{text}");
        }
    }

    #[test]
    fn an_integer_beyond_64_bits_is_refused_wherever_it_stands() {
        for (text, integer) in [
            ("18446744073709551616", "18446744073709551616"),
            ("-9223372036854775809", "-9223372036854775809"),
            (
                "{\"a\":[1,{\"b\": 18446744073709551617 }]}",
                "18446744073709551617",
            ),
            // The quote and the backslash before it do not hide what follows.
            (
                "[\"\\\"\",\"\\\\\",18446744073709551617]",
                "18446744073709551617",
            ),
        ] {
            assert_eq!(
                parse(text),
                Err(Reject::IntegerTooLong {
                    integer: integer.to_owned()
                }),
                "{text}"
            );
        }
    }

    #[test]
    fn a_number_that_is_not_a_long_integer_is_accepted() {
        for text in [
            "18446744073709551615",
            "9223372036854775808",
            "-9223372036854775808",
            "-0",
            "1e30",
            "1.0",
            "18446744073709551617.0",
            "18446744073709551617e0",
            "\"18446744073709551617\"",
            "{\"18446744073709551617\":true}",
            "\"say \\\" 18446744073709551617\"",
        ] {
            assert!(parse(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn no_json_value_at_all_is_malformed() {
        for text in ["", "   ", "\n"] {
            assert!(
                matches!(parse(text), Err(Reject::MalformedJson { .. })),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_broken_value_is_malformed() {
        for text in ["nope", "{", "{\"id\":}", "[1,]", "{\"a\" 1}"] {
            assert!(
                matches!(parse(text), Err(Reject::MalformedJson { .. })),
                "{text}"
            );
        }
    }

    #[test]
    fn stdin_is_read_to_its_end() {
        let mut source: &[u8] = b"{\"id\":\"a\"}\n";

        assert_eq!(
            read_stdin(&mut source).expect("a readable pipe"),
            "{\"id\":\"a\"}\n"
        );
    }

    #[test]
    fn stdin_that_is_not_text_is_invalid_input_rather_than_a_runtime_failure() {
        let mut source: &[u8] = &[0x7b, 0xff, 0x7d];
        let error = read_stdin(&mut source).expect_err("invalid UTF-8");

        assert!(
            matches!(error, Error::Reject(Reject::InputNotUtf8)),
            "{error}"
        );
    }
}
