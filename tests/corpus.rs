use llmcheck::check;
use serde_json::Value;

#[test]
fn corpus_cases_pass() {
    let raw = include_str!("corpus/corpus.json");
    let cases: Vec<Value> = serde_json::from_str(raw).expect("valid corpus.json");
    assert!(
        cases.len() >= 50,
        "corpus must have at least 50 cases, found {}",
        cases.len()
    );

    for case in &cases {
        let name = case["name"].as_str().expect("name");
        let schema = case["schema"].as_str().expect("schema");
        let input = case["input"].as_str().expect("input");
        let expected_exit = case["expected_exit"].as_i64().expect("expected_exit") as i32;

        let actual_exit = match check(input, schema) {
            Ok(report) if report.valid => 0,
            Ok(_) => 1,
            Err(err) => err.exit_code(),
        };

        assert_eq!(
            actual_exit, expected_exit,
            "corpus case '{name}' failed: expected exit {expected_exit}, got {actual_exit}"
        );
    }
}
