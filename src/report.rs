//! Text and JSON report formatting.

use serde_json::json;

use crate::{Report, SyntaxError};

/// Output format for validation reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Human-readable plain text.
    Text,
    /// Machine-readable JSON.
    Json,
}

/// Format a validation [`Report`] in the requested [`Format`].
///
/// # Examples
///
/// ```
/// use llmcheck::{Report, Violation};
/// use llmcheck::report::{Format, format_report};
///
/// let ok = Report { valid: true, violations: vec![] };
/// assert_eq!(format_report(&ok, Format::Text), "valid");
/// ```
#[must_use]
pub fn format_report(report: &Report, format: Format) -> String {
    match format {
        Format::Text => {
            if report.valid {
                return "valid".to_string();
            }
            let n = report.violations.len();
            let noun = if n == 1 { "problem" } else { "problems" };
            let mut out = format!("invalid: {n} {noun}");
            for v in &report.violations {
                let ptr = if v.pointer.is_empty() {
                    "(root)"
                } else {
                    v.pointer.as_str()
                };
                out.push_str(&format!("\n  {ptr}: {}", v.message));
            }
            out
        }
        Format::Json => {
            if report.valid {
                json!({ "valid": true, "errors": [] }).to_string()
            } else {
                let errors: Vec<_> = report
                    .violations
                    .iter()
                    .map(|v| json!({ "pointer": v.pointer, "message": v.message }))
                    .collect();
                json!({ "valid": false, "errors": errors }).to_string()
            }
        }
    }
}

/// Format a [`SyntaxError`] in the requested [`Format`].
///
/// # Examples
///
/// ```
/// use llmcheck::SyntaxError;
/// use llmcheck::report::{Format, format_syntax_error};
///
/// let err = SyntaxError { line: 3, column: 12, message: "expected ',' or '}'".to_string() };
/// assert_eq!(
///     format_syntax_error(&err, Format::Text),
///     "invalid: syntax error at line 3, column 12: expected ',' or '}'"
/// );
/// ```
#[must_use]
pub fn format_syntax_error(err: &SyntaxError, format: Format) -> String {
    match format {
        Format::Text => format!(
            "invalid: syntax error at line {}, column {}: {}",
            err.line, err.column, err.message
        ),
        Format::Json => json!({
            "valid": false,
            "syntax_error": {
                "line": err.line,
                "column": err.column,
                "message": err.message,
            }
        })
        .to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Violation;

    #[test]
    fn text_valid() {
        let r = Report {
            valid: true,
            violations: vec![],
        };
        assert_eq!(format_report(&r, Format::Text), "valid");
    }

    #[test]
    fn text_violations() {
        let r = Report {
            valid: false,
            violations: vec![
                Violation {
                    pointer: "/items/0/price".to_string(),
                    message: "expected number, found string".to_string(),
                },
                Violation {
                    pointer: "/status".to_string(),
                    message: "value is not one of the allowed options".to_string(),
                },
            ],
        };
        assert_eq!(
            format_report(&r, Format::Text),
            "invalid: 2 problems\n  /items/0/price: expected number, found string\n  /status: value is not one of the allowed options"
        );
    }

    #[test]
    fn text_root_violation_is_labelled_not_slash() {
        let r = Report {
            valid: false,
            violations: vec![Violation {
                pointer: String::new(),
                message: "expected object, found string".to_string(),
            }],
        };
        assert_eq!(
            format_report(&r, Format::Text),
            "invalid: 1 problem\n  (root): expected object, found string"
        );
    }

    #[test]
    fn json_violations() {
        let r = Report {
            valid: false,
            violations: vec![Violation {
                pointer: "/a".to_string(),
                message: "expected integer, found string".to_string(),
            }],
        };
        let parsed: serde_json::Value =
            serde_json::from_str(&format_report(&r, Format::Json)).unwrap();
        assert_eq!(parsed["valid"], false);
        assert_eq!(parsed["errors"][0]["pointer"], "/a");
        assert_eq!(
            parsed["errors"][0]["message"],
            "expected integer, found string"
        );
    }

    #[test]
    fn json_syntax_error() {
        let se = SyntaxError {
            line: 2,
            column: 5,
            message: "expected value".to_string(),
        };
        let parsed: serde_json::Value =
            serde_json::from_str(&format_syntax_error(&se, Format::Json)).unwrap();
        assert_eq!(parsed["valid"], false);
        assert_eq!(parsed["syntax_error"]["line"], 2);
        assert_eq!(parsed["syntax_error"]["column"], 5);
    }
}
