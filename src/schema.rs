//! JSON Schema loading, local-only `$ref` enforcement (D-003), and compilation.

use jsonschema::Validator;
use serde_json::Value;

use crate::error::Error;

/// Parse and compile a JSON Schema, rejecting any non-local `$ref` (D-003).
///
/// # Examples
///
/// ```
/// use llmcheck::schema::compile_schema;
///
/// let validator = compile_schema(r#"{"type": "object"}"#).unwrap();
/// assert!(validator.is_valid(&serde_json::json!({})));
/// ```
pub fn compile_schema(schema_str: &str) -> Result<Validator, Error> {
    let schema_val: Value =
        serde_json::from_str(schema_str).map_err(|e| Error::Schema(e.to_string()))?;

    reject_remote_refs(&schema_val)?;

    jsonschema::validator_for(&schema_val).map_err(|e| Error::Schema(e.to_string()))
}

/// Keywords whose string value names a schema to resolve (D-003 covers all of them).
const REF_KEYWORDS: [&str; 3] = ["$ref", "$dynamicRef", "$recursiveRef"];

fn reject_remote_refs(val: &Value) -> Result<(), Error> {
    match val {
        Value::Object(map) => {
            let remote = REF_KEYWORDS.iter().find_map(|key| match map.get(*key) {
                Some(Value::String(target)) if !target.starts_with('#') => Some(target.clone()),
                _ => None,
            });
            if let Some(target) = remote {
                return Err(Error::RemoteRef(target));
            }
            for child in map.values() {
                reject_remote_refs(child)?;
            }
        }
        Value::Array(arr) => {
            for child in arr {
                reject_remote_refs(child)?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_schema_compiles() {
        let v = compile_schema(r#"{"type": "object", "required": ["id"]}"#);
        assert!(v.is_ok());
    }

    #[test]
    fn local_fragment_ref_allowed() {
        let schema = r##"{
            "$defs": { "num": { "type": "number" } },
            "type": "object",
            "properties": { "x": { "$ref": "#/$defs/num" } }
        }"##;
        assert!(compile_schema(schema).is_ok());
    }

    #[test]
    fn http_ref_rejected_with_exit_2() {
        let schema = r#"{"$ref": "https://example.com/schema.json"}"#;
        let err = compile_schema(schema).unwrap_err();
        assert!(matches!(err, Error::RemoteRef(_)));
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn relative_file_ref_rejected_with_exit_2() {
        let schema = r#"{"properties": {"a": {"$ref": "./other.json"}}}"#;
        let err = compile_schema(schema).unwrap_err();
        assert!(matches!(err, Error::RemoteRef(_)));
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn invalid_schema_json_returns_exit_2() {
        let err = compile_schema("{not json").unwrap_err();
        assert!(matches!(err, Error::Schema(_)));
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn dynamic_ref_remote_rejected_with_exit_2() {
        let err = compile_schema(r#"{"$dynamicRef": "https://example.com/a.json#x"}"#).unwrap_err();
        assert!(matches!(err, Error::RemoteRef(_)));
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn recursive_ref_remote_rejected_with_exit_2() {
        let err = compile_schema(r#"{"properties": {"a": {"$recursiveRef": "other.json"}}}"#)
            .unwrap_err();
        assert!(matches!(err, Error::RemoteRef(_)));
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn invalid_schema_keyword_returns_exit_2() {
        let err = compile_schema(r#"{"type": 12345}"#).unwrap_err();
        assert!(matches!(err, Error::Schema(_)));
        assert_eq!(err.exit_code(), 2);
    }
}
