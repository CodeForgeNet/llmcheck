use std::io::Write;
use std::process::{Command, Stdio};

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_llmcheck")
}

fn run_cli(args: &[&str], stdin_data: Option<&str>) -> std::process::Output {
    let mut cmd = Command::new(bin_path());
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());

    if stdin_data.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }

    let mut child = cmd.spawn().expect("spawn llmcheck");
    if let Some(data) = stdin_data {
        let mut stdin = child.stdin.take().expect("stdin");
        stdin.write_all(data.as_bytes()).expect("write stdin");
    }
    child.wait_with_output().expect("wait")
}

#[test]
fn exit_0_valid_stdin_text_and_json() {
    let dir = std::env::temp_dir();
    let schema_path = dir.join("llmcheck_test_valid_schema.json");
    std::fs::write(&schema_path, r#"{"type":"object","required":["id"]}"#).unwrap();

    let out = run_cli(
        &["--schema", schema_path.to_str().unwrap()],
        Some(r#"{"id": 1}"#),
    );
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "valid");
    assert!(out.stderr.is_empty());

    let out_json = run_cli(
        &[
            "--schema",
            schema_path.to_str().unwrap(),
            "--format",
            "json",
        ],
        Some(r#"{"id": 1}"#),
    );
    assert_eq!(out_json.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_slice(&out_json.stdout).unwrap();
    assert_eq!(v["valid"], true);
}

#[test]
fn exit_1_schema_violation_text_and_json_no_secret_echo() {
    let dir = std::env::temp_dir();
    let schema_path = dir.join("llmcheck_test_secret_schema.json");
    std::fs::write(
        &schema_path,
        r#"{"type":"object","properties":{"token":{"type":"integer"},"role":{"enum":["user","admin"]}},"additionalProperties":false}"#,
    )
    .unwrap();

    let secret = "TOP_SECRET_API_KEY_998877";
    let input = format!(r#"{{"token": "{secret}", "role": "{secret}", "extra_key": "{secret}"}}"#);

    let out_text = run_cli(&["--schema", schema_path.to_str().unwrap()], Some(&input));
    assert_eq!(out_text.status.code(), Some(1));
    let stdout_text = String::from_utf8_lossy(&out_text.stdout);
    assert!(stdout_text.contains("invalid: 3 problems"));
    assert!(!stdout_text.contains(secret));
    assert!(!stdout_text.contains("extra_key"));

    let out_json = run_cli(
        &[
            "--schema",
            schema_path.to_str().unwrap(),
            "--format",
            "json",
        ],
        Some(&input),
    );
    assert_eq!(out_json.status.code(), Some(1));
    let stdout_json = String::from_utf8_lossy(&out_json.stdout);
    assert!(!stdout_json.contains(secret));
    let v: serde_json::Value = serde_json::from_slice(&out_json.stdout).unwrap();
    assert_eq!(v["valid"], false);
    assert_eq!(v["errors"].as_array().unwrap().len(), 3);
}

#[test]
fn exit_1_syntax_error_text_and_json() {
    let dir = std::env::temp_dir();
    let schema_path = dir.join("llmcheck_test_syntax_schema.json");
    std::fs::write(&schema_path, r#"{}"#).unwrap();

    let out = run_cli(
        &["--schema", schema_path.to_str().unwrap()],
        Some("{\n  \"a\": 1\n  \"b\": 2\n}"),
    );
    assert_eq!(out.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("invalid: syntax error at line 3, column 3"));

    let out_json = run_cli(
        &[
            "--schema",
            schema_path.to_str().unwrap(),
            "--format",
            "json",
        ],
        Some("{"),
    );
    assert_eq!(out_json.status.code(), Some(1));
    let v: serde_json::Value = serde_json::from_slice(&out_json.stdout).unwrap();
    assert_eq!(v["valid"], false);
    assert!(v["syntax_error"]["line"].is_u64());
}

#[test]
fn exit_2_usage_missing_file_invalid_schema_remote_ref_and_max_bytes() {
    // Missing --schema -> clap usage error (exit 2)
    let out_usage = run_cli(&[], Some("{}"));
    assert_eq!(out_usage.status.code(), Some(2));

    let dir = std::env::temp_dir();

    // Missing input file -> exit 2
    let ok_schema = dir.join("llmcheck_test_ok_schema.json");
    std::fs::write(&ok_schema, r#"{}"#).unwrap();
    let out_missing = run_cli(
        &[
            "--schema",
            ok_schema.to_str().unwrap(),
            "/nonexistent/llmcheck_input.json",
        ],
        None,
    );
    assert_eq!(out_missing.status.code(), Some(2));

    // Invalid schema -> exit 2
    let bad_schema = dir.join("llmcheck_test_bad_schema.json");
    std::fs::write(&bad_schema, r#"{"type": 999}"#).unwrap();
    let out_bad_schema = run_cli(&["--schema", bad_schema.to_str().unwrap()], Some("{}"));
    assert_eq!(out_bad_schema.status.code(), Some(2));

    // Remote $ref -> exit 2
    let ref_schema = dir.join("llmcheck_test_ref_schema.json");
    std::fs::write(&ref_schema, r#"{"$ref": "https://example.com/a.json"}"#).unwrap();
    let out_ref = run_cli(&["--schema", ref_schema.to_str().unwrap()], Some("{}"));
    assert_eq!(out_ref.status.code(), Some(2));

    // --max-bytes exceeded -> exit 2
    let out_cap = run_cli(
        &["--schema", ok_schema.to_str().unwrap(), "--max-bytes", "4"],
        Some(r#"{"a":1}"#),
    );
    assert_eq!(out_cap.status.code(), Some(2));
}
