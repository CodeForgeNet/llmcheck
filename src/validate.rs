//! Schema validation and deterministic violation formatting (D-004, D-005).

use jsonschema::{
    Validator,
    error::{TypeKind, ValidationError, ValidationErrorKind},
    primitive_type::PrimitiveType,
};
use serde_json::Value;

use crate::error::Violation;

/// Validate `instance` against `validator`, returning violations sorted by JSON Pointer.
///
/// Error messages describe expected vs. found types without echoing input values (D-005).
///
/// # Examples
///
/// ```
/// use llmcheck::schema::compile_schema;
/// use llmcheck::validate::validate_value;
///
/// let validator = compile_schema(r#"{"type": "number"}"#).unwrap();
/// let violations = validate_value(&validator, &serde_json::json!("oops"));
/// assert_eq!(violations.len(), 1);
/// assert_eq!(violations[0].message, "expected number, found string");
/// ```
#[must_use]
pub fn validate_value(validator: &Validator, instance: &Value) -> Vec<Violation> {
    let mut violations: Vec<Violation> = validator
        .iter_errors(instance)
        .map(|err| Violation {
            pointer: err.instance_path.to_string(),
            message: format_violation(&err),
        })
        .collect();

    violations.sort_by(|a, b| {
        a.pointer
            .cmp(&b.pointer)
            .then_with(|| a.message.cmp(&b.message))
    });
    violations
}

fn format_violation(err: &ValidationError<'_>) -> String {
    match &err.kind {
        ValidationErrorKind::Type { kind } => {
            let expected = match kind {
                TypeKind::Single(pt) => pt.to_string(),
                TypeKind::Multiple(bm) => bm
                    .into_iter()
                    .map(|pt| pt.to_string())
                    .collect::<Vec<_>>()
                    .join(" or "),
            };
            let found = PrimitiveType::from(err.instance.as_ref());
            format!("expected {expected}, found {found}")
        }
        ValidationErrorKind::Required { property } => match property.as_str() {
            Some(name) => format!("missing required property '{name}'"),
            None => "missing required property".to_string(),
        },
        ValidationErrorKind::Enum { .. } => "value is not one of the allowed options".to_string(),
        ValidationErrorKind::AdditionalProperties { .. } => {
            "additional properties are not allowed".to_string()
        }
        ValidationErrorKind::Pattern { .. } => "value does not match pattern".to_string(),
        ValidationErrorKind::Constant { .. } => {
            "value does not match expected constant".to_string()
        }
        ValidationErrorKind::UnevaluatedProperties { .. } => {
            "unevaluated properties are not allowed".to_string()
        }
        _ => err.masked().to_string().to_lowercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::compile_schema;

    #[test]
    fn keyword_type() {
        let v = compile_schema(r#"{"type": "number"}"#).unwrap();
        let errs = validate_value(&v, &serde_json::json!("bad"));
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].pointer, "");
        assert_eq!(errs[0].message, "expected number, found string");
    }

    #[test]
    fn keyword_required() {
        let v = compile_schema(r#"{"type": "object", "required": ["id"]}"#).unwrap();
        let errs = validate_value(&v, &serde_json::json!({}));
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].message, "missing required property 'id'");
    }

    #[test]
    fn keyword_enum() {
        let v = compile_schema(r#"{"enum": ["open", "closed"]}"#).unwrap();
        let errs = validate_value(&v, &serde_json::json!("SECRET_ENUM_VAL"));
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].message, "value is not one of the allowed options");
        assert!(!errs[0].message.contains("SECRET_ENUM_VAL"));
    }

    #[test]
    fn keyword_additional_properties() {
        let v = compile_schema(
            r#"{"type": "object", "properties": {"a": {"type": "integer"}}, "additionalProperties": false}"#,
        )
        .unwrap();
        let errs = validate_value(&v, &serde_json::json!({"a": 1, "secret_key": "secret_val"}));
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].message, "additional properties are not allowed");
        assert!(!errs[0].message.contains("secret_val"));
        assert!(!errs[0].message.contains("secret_key"));
    }

    #[test]
    fn keyword_items() {
        let v = compile_schema(r#"{"type": "array", "items": {"type": "integer"}}"#).unwrap();
        let errs = validate_value(&v, &serde_json::json!([1, "two", 3]));
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].pointer, "/1");
        assert_eq!(errs[0].message, "expected integer, found string");
    }

    #[test]
    fn keyword_pattern() {
        let v = compile_schema(r#"{"type": "string", "pattern": "^[0-9]+$"}"#).unwrap();
        let errs = validate_value(&v, &serde_json::json!("SECRET_ABC"));
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].message, "value does not match pattern");
        assert!(!errs[0].message.contains("SECRET_ABC"));
    }

    #[test]
    fn violations_are_sorted_by_pointer() {
        let v = compile_schema(
            r#"{
                "type": "object",
                "properties": {
                    "b": {"type": "number"},
                    "a": {"type": "number"}
                }
            }"#,
        )
        .unwrap();
        let errs = validate_value(&v, &serde_json::json!({"b": "x", "a": "y"}));
        assert_eq!(errs.len(), 2);
        assert_eq!(errs[0].pointer, "/a");
        assert_eq!(errs[1].pointer, "/b");
    }

    #[test]
    fn fallback_masked_does_not_echo_input_values() {
        let cases = [
            (
                r#"{"type": "string", "minLength": 50}"#,
                serde_json::json!("SECRET_SHORT"),
            ),
            (
                r#"{"type": "integer", "minimum": 100}"#,
                serde_json::json!(42),
            ),
            (
                r#"{"type": "integer", "multipleOf": 10}"#,
                serde_json::json!(73),
            ),
            (
                r#"{"not": {"type": "string"}}"#,
                serde_json::json!("SECRET_NOT"),
            ),
            (
                r#"{"oneOf": [{"const": "a"}, {"const": "b"}]}"#,
                serde_json::json!("SECRET_ONEOF"),
            ),
        ];
        for (schema, instance) in cases {
            let v = compile_schema(schema).unwrap();
            let errs = validate_value(&v, &instance);
            assert!(!errs.is_empty(), "expected violation for {schema}");
            let secret = instance.to_string();
            let secret = secret.trim_matches('"');
            for err in errs {
                assert!(
                    !err.message.contains(secret),
                    "leaked input value {secret:?} in message {:?} for schema {schema}",
                    err.message
                );
            }
        }
    }
}
