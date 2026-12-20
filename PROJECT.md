# llmcheck: Project Spec

Status: pre-build. Owner: CodeForgeNet. Last updated: 2026-12-16.

---

## 1. PRD

### Problem

Programs that consume LLM output assume it is valid JSON matching a schema. When it isn't, failures surface late, far from the cause, or as silently wrong data. Current fixes are ad hoc: regex, try/except, and "repair" libraries that guess.

### Product

llmcheck is a small Rust command-line tool that validates LLM output against a JSON Schema. It passes valid input, fails invalid input with the location of each problem, and never modifies or repairs input.

### Users

- Developers piping LLM output into scripts or CI pipelines.
- Developers embedding validation in Rust code through the library crate.

### Goals (v1)

1. Validate JSON from stdin or a file against a local JSON Schema.
2. Report every violation with a JSON Pointer path and a short message. Report line and column for syntax errors.
3. Use exit codes that CI can act on.
4. Offer a machine-readable output format.
5. Ship as a single binary and as a crate on crates.io.

### Non-goals (v1)

- Repairing, coercing, or guessing at fixes.
- Calling any LLM or network service.
- YAML, TOML, or any format other than JSON.
- Streaming or partial validation.
- Resolving remote `$ref` targets.
- A GUI or web interface.

### Success criteria

- A fixed corpus of at least 50 cases, including malformed and adversarial inputs, passes with the expected result.
- No input causes a panic. A fuzz target runs for an agreed duration without crashing.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` all pass on Linux, macOS, and Windows.
- The README includes a CI example that fails on a real invalid file.

---

## 2. ARCHITECTURE

### Layout

```
llmcheck/
  Cargo.toml
  src/
    lib.rs        public API: check()
    main.rs       CLI parsing and exit codes only
    input.rs      read stdin or file with a size cap
    parse.rs      JSON parse; syntax errors carry line and column
    schema.rs     load and compile schema; reject remote refs
    validate.rs   run schema; collect violations; sort by pointer
    report.rs     text and JSON output formatting
    error.rs      Error enum (thiserror)
  tests/
    corpus/       input and schema pairs (valid and invalid)
    cli.rs        end-to-end tests of the binary
```

### Data flow

```
bytes -> input.rs (size check)
      -> parse.rs (Value, or SyntaxError with line/column)
      -> schema.rs (compiled schema, or SchemaError)
      -> validate.rs (Vec<Violation>)
      -> report.rs (text or JSON)
      -> exit code
```

### Key types

- `Violation { pointer: String, message: String }`. `pointer` is an RFC 6901 JSON Pointer.
- `SyntaxError { line: usize, column: usize, message: String }`.
- `Error` enum covering input, syntax, schema, and I/O failures. Each variant maps to one exit code.

### Exit codes (public contract)

| Code | Meaning |
|------|---------|
| 0 | Input is valid |
| 1 | Input is invalid (syntax error or schema violation) |
| 2 | Usage error, unreadable input, invalid schema, or rejected schema reference |

Changing these codes is a breaking change and requires a major version bump.

### Architectural decisions

- **D-001 Input cap.** Input is capped at 10 MiB by default and checked before parsing. Override with `--max-bytes`. This prevents memory exhaustion.
- **D-002 Position reporting.** Line and column are reported only for syntax errors. Schema violations report the JSON Pointer only. The schema engine returns pointers, not source spans, and adding span tracking is a parser change too large for v1.
- **D-003 No remote references.** Any `$ref` other than a local fragment such as `#/definitions/x` is rejected with exit 2. The tool makes no network calls and reads no files beyond the input and schema.
- **D-004 Deterministic output.** Violations are sorted by pointer, so the same input always produces the same report.
- **D-005 No value echo.** Error messages describe types, not values. LLM output can contain secrets or personal data, and error logs often get stored.

### Dependencies

Each dependency is required. Dev dependencies are kept to a minimum.

- `serde_json`: parsing and syntax error positions
- `jsonschema`: validation engine
- `clap` (derive feature): CLI parsing
- `thiserror`: error types

---

## 3. RULES

### Behavior rules

- Never modify input. Write only the report to stdout. Write usage and I/O errors to stderr.
- Never make network calls.
- Never guess at a fix. If the correct fix is ambiguous, report the problem and stop.
- Output is deterministic. The same input and schema always produce the same output.

### Code rules

- No `unwrap()`, `expect()`, `panic!()`, or indexing that can panic in non-test code. Use `?` and typed errors.
- No `unsafe`. Enforce with `#![forbid(unsafe_code)]` in `lib.rs`.
- Before merge, these must pass: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`.
- No `TODO` or `FIXME` comments in merged code. Open an issue instead.
- Every public item has a doc comment. Public functions include a runnable example.
- Every `Error` variant has at least one test that triggers it.
- `rust-version` is set in `Cargo.toml` and tested in CI.
- A new dependency needs a decision entry in MEMORY below before it is added.

### Security rules

- The input size cap is enforced before parsing.
- Nesting depth is limited. `serde_json`'s default recursion limit is relied on, and a test confirms it.
- Schema references are local only (D-003).
- Error output never contains input values (D-005). A test puts a known secret string in the input and asserts it never appears in the output.
- All input is treated as hostile. Every parser path has a test with malformed input.

### Process rules

- Work order: spec change, then tests, then code, then docs.
- Architectural problems found mid-build are recorded in MEMORY before work continues.
- Scope changes go into Non-goals or a v2 list. They are never added to v1 silently.

---

## 4. DESIGN

### CLI

```
llmcheck --schema <FILE> [INPUT]
```

| Flag | Default | Purpose |
|------|---------|---------|
| `--schema <FILE>` | required | JSON Schema to validate against |
| `[INPUT]` | stdin | File to validate; `-` or omitted reads stdin |
| `--format <text\|json>` | `text` | Output format |
| `--max-bytes <N>` | `10485760` | Input size cap |
| `--help`, `--version` | | Standard |

Usage examples:

```bash
llmcheck --schema schema.json output.json
cat output.json | llmcheck --schema schema.json
llmcheck --schema schema.json --format json output.json
```

### Text output

Valid input prints `valid` to stdout and exits 0.

Schema violations:

```
invalid: 2 problems
  /items/0/price: expected number, found string
  /status: value is not one of the allowed options
```

Syntax error:

```
invalid: syntax error at line 3, column 12: expected ',' or '}'
```

### JSON output

```json
{
  "valid": false,
  "errors": [
    { "pointer": "/items/0/price", "message": "expected number, found string" }
  ]
}
```

Syntax error:

```json
{
  "valid": false,
  "syntax_error": { "line": 3, "column": 12, "message": "expected ',' or '}'" }
}
```

Usage and I/O errors go to stderr as plain text, regardless of `--format`.

### Message style

Short and lowercase. State the expected type and the found type. Never include the value itself (D-005).

### CI example

```yaml
- name: Validate LLM output
  run: llmcheck --schema schemas/answer.json output/answer.json
```

The install step is either `cargo install llmcheck` or a download of the release binary.

### Library API

```rust
pub fn check(input: &str, schema: &str) -> Result<Report, Error>

pub struct Report {
    pub valid: bool,
    pub violations: Vec<Violation>,
}
```

---

## 5. TASK

Legend: `[ ]` open, `[x]` done.

### Phase 0: Setup

- [x] Confirm `llmcheck` is free on crates.io. If it is taken, choose a new name and update this file.
- [x] Create the crate with both lib and bin targets.
- [x] Set `rust-version`, `license = "MIT"`, `repository`, `description`, and `keywords` in `Cargo.toml`.
- [x] Add `#![forbid(unsafe_code)]` to `lib.rs`.
- [ ] Create the GitHub repo under CodeForgeNet with LICENSE and a README stub. (LICENSE and README.md created locally; remote repo pending)
- [x] Add CI: fmt, clippy, and test on Linux, macOS, and Windows.

### Phase 1: Input and parse

- [x] `input.rs`: read stdin or a file with the size cap. Return a typed error on overflow.
- [x] `parse.rs`: parse JSON and map syntax errors to line and column.
- [x] Tests: empty input, UTF-8 BOM, invalid UTF-8, oversized input, deep nesting, top-level scalar.

### Phase 2: Schema and validate

- [x] `schema.rs`: load and compile the schema. Reject remote `$ref` with exit 2.
- [x] `validate.rs`: collect all violations and sort by pointer.
- [x] Tests for each keyword in use: `type`, `required`, `enum`, `additionalProperties`, `items`, `pattern`.
- [x] Test that an invalid schema returns exit 2, not exit 1.
- [x] Build a corpus of at least 50 input and schema pairs under `tests/corpus/`.

### Phase 3: CLI and reporting

- [x] `main.rs`: clap argument parsing and exit code mapping.
- [x] `report.rs`: text and JSON formats.
- [x] End-to-end tests for each exit code and each output format.
- [x] Test that no input value appears in any output.

### Phase 4: Hardening

- [x] Add a `cargo-fuzz` target for parse and validate. Run it for the agreed duration with no crashes.
- [x] Grep `src/` for `unwrap`, `expect`, and `panic` and confirm none remain in non-test code.
- [x] Measure validation time on a 10 MiB input and record the result in MEMORY.

### Phase 5: Release

- [x] README: install, usage, exit codes, CI example, and a real failing CI log.
- [x] CHANGELOG entry for 0.1.0.
- [ ] Tag `v0.1.0` and publish a GitHub Release with binaries for Linux, macOS, and Windows.
- [ ] Run `cargo publish`.
- [ ] Post once in Rust and LLM developer communities.

---

## 6. MEMORY

Persistent project facts and decisions. When a decision changes, add a new entry that supersedes the old one. Do not delete history.

### Project facts

- Name: llmcheck (confirmed free on crates.io)
- Owner: CodeForgeNet
- License: MIT
- Language: Rust, stable toolchain
- v1 scope: JSON input only

### Decisions log

- **D-001** (2026-12-16): Input cap of 10 MiB by default, overridable with `--max-bytes`.
- **D-002** (2026-12-16): Line and column reported only for syntax errors. Schema violations report the JSON Pointer only. Supersedes the earlier plan to show line numbers for schema errors.
- **D-003** (2026-12-16): Remote `$ref` is rejected with exit 2. No network access by design.
- **D-004** (2026-12-16): Violations sorted by pointer for deterministic output.
- **D-005** (2026-12-16): Error output never echoes input values, only types.
- **D-006** (2026-12-16): Stay on Rust 1.85 MSRV. No let-chains (stable only from 1.88); use `is_ok_and` and plain `if`. Verified with `cargo +1.85.0 check --all-targets`.
- **D-007** (2026-12-16): D-003 covers `$ref`, `$dynamicRef`, and `$recursiveRef`. Each non-local target is rejected with exit 2.
- **D-008** (2026-12-16): Text output labels root-level violations `(root)`. JSON keeps the RFC 6901 empty pointer `""`.
- **D-009** (2026-12-16): Syntax error line and column are clamped to 1-based. Empty input reports `line 1, column 1`.

### Open questions

- **Q-001:** Add YAML input in v2? Decide after v1 usage feedback.
- **Q-002:** Emit GitHub Actions annotations? Defer to v1.1.
- **Q-003:** Expose a compiled-schema handle so one schema can be reused across many inputs? Decide when the first embedding use case appears.

### Dependency log

- `serde_json`: parsing and syntax positions (required)
- `jsonschema`: validation engine (required)
- `clap`: CLI parsing (required)
- `thiserror`: error types (required)

### Session log

- 2026-12-16: Spec created. No code written yet.
- 2026-12-16: Review fixes applied (D-006 to D-009, remote-ref coverage, README and CHANGELOG corrected). fmt, clippy (`-D warnings`), and 44 tests pass; MSRV 1.85.0 check passes. Still open: fuzz run (Phase 4), `git status` and commit (Phase 5).
- 2026-12-16: Implemented Phases 0–4 + README/CHANGELOG. 10 MiB (10,484,726 bytes) valid JSON array validated in 126.6 ms (`--release`).
- 2026-12-16: Ran `cargo +nightly fuzz run fuzz_check -- -max_total_time=600` (5,439,190 runs in 601s, cov 2334, 0 crashes).