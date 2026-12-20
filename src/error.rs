//! Error and diagnostic types for `llmcheck`.

use thiserror::Error;

/// A JSON syntax error with 1-based line and column numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxError {
    /// 1-based line number where the syntax error was detected.
    pub line: usize,
    /// 1-based column number where the syntax error was detected.
    pub column: usize,
    /// Short description of the syntax error.
    pub message: String,
}

/// A single schema validation failure at a JSON Pointer location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// RFC 6901 JSON Pointer to the failing value (empty string for root).
    pub pointer: String,
    /// Short lowercase message describing the expected vs. found types.
    pub message: String,
}

/// Errors returned by `llmcheck`.
#[derive(Debug, Error)]
pub enum Error {
    /// I/O error reading input or schema file.
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),

    /// Input exceeded the configured byte limit.
    #[error("input exceeds maximum size of {max_bytes} bytes")]
    InputTooLarge {
        /// Configured maximum size in bytes.
        max_bytes: usize,
    },

    /// Input bytes were not valid UTF-8.
    #[error("input is not valid UTF-8")]
    InvalidUtf8,

    /// Input was not valid JSON.
    #[error("syntax error at line {}, column {}: {}", .0.line, .0.column, .0.message)]
    Syntax(SyntaxError),

    /// Schema was not valid JSON or failed to compile as a JSON Schema.
    #[error("invalid schema: {0}")]
    Schema(String),

    /// Schema contained a non-local `$ref` (D-003).
    #[error("remote $ref is not allowed: {0}")]
    RemoteRef(String),
}

impl Error {
    /// Map this error to the public CLI exit code contract.
    ///
    /// Returns `1` for invalid input (syntax errors) and `2` for usage,
    /// I/O, input-cap, UTF-8, or schema errors.
    ///
    /// # Examples
    ///
    /// ```
    /// use llmcheck::error::{Error, SyntaxError};
    ///
    /// let err = Error::Syntax(SyntaxError {
    ///     line: 1,
    ///     column: 1,
    ///     message: "expected value".to_string(),
    /// });
    /// assert_eq!(err.exit_code(), 1);
    /// assert_eq!(Error::InputTooLarge { max_bytes: 10 }.exit_code(), 2);
    /// ```
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Syntax(_) => 1,
            Self::Io(_)
            | Self::InputTooLarge { .. }
            | Self::InvalidUtf8
            | Self::Schema(_)
            | Self::RemoteRef(_) => 2,
        }
    }
}
