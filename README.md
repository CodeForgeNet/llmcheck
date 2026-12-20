# llmcheck

[![crates.io](https://img.shields.io/crates/v/llmcheck.svg)](https://crates.io/crates/llmcheck)
[![CI](https://github.com/CodeForgeNet/llmcheck/actions/workflows/ci.yml/badge.svg)](https://github.com/CodeForgeNet/llmcheck/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Validate LLM output against a JSON Schema. Passes valid input, fails invalid input with the location of each problem, and never modifies or repairs input.

Built for teams running LLMs in CI, agent pipelines, and backend services that need a strict, predictable gate before consuming model output:

- **Deterministic:** Violations sorted by JSON Pointer (`text` or `json` output, standard `0`/`1`/`2` exit codes).
- **Safe for sensitive logs:** Error messages never echo input values (safe when validating payloads with PII or secrets).
- **No network access:** Rejects non-local `$ref`, `$dynamicRef`, and `$recursiveRef` targets.
- **Bounded & memory-safe:** 10 MiB default input cap (`--max-bytes`), `#![forbid(unsafe_code)]`, single Rust binary.

**Not included:** no JSON auto-repair, no markdown fence stripping, no LLM API calls.

## Install

Requires Rust 1.85 or newer.

```bash
cargo install llmcheck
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

With `--format json`:

```json
{"valid":false,"errors":[{"pointer":"/items/0/price","message":"expected number, found string"},{"pointer":"/status","message":"value is not one of the allowed options"}]}
```

## Library API

```rust
let report = llmcheck::check(r#"{"price": 10}"#, r#"{"type": "object", "required": ["price"]}"#)?;
assert!(report.valid);
```

## License

MIT — see [LICENSE](LICENSE).
