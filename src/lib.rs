#![forbid(unsafe_code)]
//! Validate LLM output against a JSON Schema.

pub mod error;
pub mod input;
pub mod parse;
pub mod report;
pub mod schema;
pub mod validate;

pub use error::{Error, SyntaxError, Violation};

/// Result of validating JSON input against a JSON Schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// `true` when the input is valid JSON and satisfies the schema.
    pub valid: bool,
    /// Schema violations sorted by JSON Pointer (empty when valid).
    pub violations: Vec<Violation>,
}

/// Validate `input` JSON text against `schema` JSON Schema text.
///
/// # Examples
///
/// ```
/// use llmcheck::check;
///
/// let report = check(r#"{"price": 10}"#, r#"{"type": "object", "required": ["price"]}"#).unwrap();
/// assert!(report.valid);
/// assert!(report.violations.is_empty());
/// ```
pub fn check(input: &str, schema: &str) -> Result<Report, Error> {
    let validator = schema::compile_schema(schema)?;
    let value = parse::parse_json(input)?;
    let violations = validate::validate_value(&validator, &value);
    Ok(Report {
        valid: violations.is_empty(),
        violations,
    })
}
