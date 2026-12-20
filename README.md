# llmcheck

Validate LLM output against a JSON Schema. Passes valid input, fails invalid input with the location of each problem, and never modifies or repairs input.

## Install

Requires Rust 1.85 or newer.

```bash
# From a checkout of this repository
cargo install --path .
```

## Usage

```bash
llmcheck --schema schema.json output.json
cat output.json | llmcheck --schema schema.json
llmcheck --schema schema.json --format json output.json
```

| Flag | Default | Purpose |
|------|---------|---------|
| `--schema <FILE>` | required | JSON Schema to validate against |
| `[INPUT]` | stdin | File to validate; `-` or omitted reads stdin |
| `--format <text\|json>` | `text` | Output format |
| `--max-bytes <N>` | `10485760` | Input size cap (10 MiB) |

## Exit codes

| Code | Meaning |
|------|---------|
| `0` | Input is valid |
| `1` | Input is invalid (syntax error or schema violation) |
| `2` | Usage error, unreadable input, invalid schema, or rejected `$ref` |

## CI example

```yaml
- name: Validate LLM output
  run: llmcheck --schema schemas/answer.json output/answer.json
```

Example output from a real run (exit code 1, so the CI step fails):

```text
$ llmcheck --schema schemas/answer.json output/answer.json
invalid: 2 problems
  /items/0/price: expected number, found string
  /status: value is not one of the allowed options
$ echo $?
1
```

## Library API

```rust
let report = llmcheck::check(r#"{"price": 10}"#, r#"{"type": "object", "required": ["price"]}"#)?;
assert!(report.valid);
```
