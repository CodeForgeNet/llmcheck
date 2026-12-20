# Changelog

## Unreleased (planned 0.1.0)

- Initial release of `llmcheck` CLI and library crate (`llmcheck::check`).
- Enforces 10 MiB default input size cap (`--max-bytes`), rejects non-local `$ref` targets, sorts violations deterministically by JSON Pointer, and never echoes input values in error messages.
- Supports `text` and `json` output formats (`--format`) and standard CI exit codes (`0`, `1`, `2`).
