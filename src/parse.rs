//! JSON parsing with line and column syntax error reporting.

use serde_json::Value;

use crate::error::{Error, SyntaxError};

/// Parse `input` as JSON, mapping syntax errors to [`Error::Syntax`] with 1-based line and column.
///
/// # Examples
///
/// ```
/// use llmcheck::parse::parse_json;
///
/// let val = parse_json("{\"a\": 1}").unwrap();
/// assert_eq!(val["a"], 1);
/// ```
pub fn parse_json(input: &str) -> Result<Value, Error> {
    serde_json::from_str(input).map_err(|err| {
        let full = err.to_string();
        let message = full.split(" at line ").next().unwrap_or(&full).to_string();
        Error::Syntax(SyntaxError {
            line: err.line().max(1),
            column: err.column().max(1),
            message,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_is_syntax_error() {
        let err = parse_json("").unwrap_err();
        assert!(matches!(
            err,
            Error::Syntax(SyntaxError {
                line: 1,
                column: 1,
                ..
            })
        ));
        assert_eq!(err.exit_code(), 1);
    }

    #[test]
    fn utf8_bom_is_rejected_without_modification() {
        let err = parse_json("\u{FEFF}{}").unwrap_err();
        assert!(matches!(
            err,
            Error::Syntax(SyntaxError {
                line: 1,
                column: 1,
                ..
            })
        ));
    }

    #[test]
    fn deep_nesting_hits_recursion_limit() {
        let depth = 200;
        let deep = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        let err = parse_json(&deep).unwrap_err();
        assert!(matches!(err, Error::Syntax(_)));
        assert_eq!(err.exit_code(), 1);
    }

    #[test]
    fn top_level_scalars_parse() {
        assert_eq!(parse_json("42").unwrap(), serde_json::json!(42));
        assert_eq!(parse_json("\"ok\"").unwrap(), serde_json::json!("ok"));
        assert_eq!(parse_json("true").unwrap(), serde_json::json!(true));
        assert_eq!(parse_json("null").unwrap(), serde_json::json!(null));
    }

    #[test]
    fn malformed_json_reports_line_and_column() {
        let err = parse_json("{\n  \"a\": 1\n  \"b\": 2\n}").unwrap_err();
        match err {
            Error::Syntax(se) => {
                assert_eq!(se.line, 3);
                assert_eq!(se.column, 3);
                assert!(!se.message.is_empty());
            }
            other => panic!("expected syntax error, got {other:?}"),
        }
    }
}
