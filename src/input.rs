//! Input reading with a hard byte-size cap (D-001).

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use crate::error::Error;

/// Default maximum input size: 10 MiB.
pub const DEFAULT_MAX_BYTES: usize = 10 * 1024 * 1024;

/// Read UTF-8 text from `reader`, failing with [`Error::InputTooLarge`] if it exceeds `max_bytes`.
///
/// # Examples
///
/// ```
/// use llmcheck::input::read_capped;
///
/// let data = b"{\"ok\": true}";
/// let text = read_capped(&data[..], 1024).unwrap();
/// assert_eq!(text, "{\"ok\": true}");
/// ```
pub fn read_capped<R: Read>(reader: R, max_bytes: usize) -> Result<String, Error> {
    let limit = (max_bytes as u64).saturating_add(1);
    let mut buf = Vec::new();
    reader.take(limit).read_to_end(&mut buf)?;
    if buf.len() > max_bytes {
        return Err(Error::InputTooLarge { max_bytes });
    }
    String::from_utf8(buf).map_err(|_| Error::InvalidUtf8)
}

/// Read UTF-8 text from a file path, or from stdin when `path` is `None` or `"-"`.
///
/// # Examples
///
/// ```no_run
/// use std::path::Path;
/// use llmcheck::input::{DEFAULT_MAX_BYTES, read_input};
///
/// let text = read_input(Some(Path::new("output.json")), DEFAULT_MAX_BYTES)?;
/// # Ok::<(), llmcheck::error::Error>(())
/// ```
pub fn read_input(path: Option<&Path>, max_bytes: usize) -> Result<String, Error> {
    match path {
        None => read_capped(io::stdin().lock(), max_bytes),
        Some(p) if p == Path::new("-") => read_capped(io::stdin().lock(), max_bytes),
        Some(p) => {
            let file = File::open(p)?;
            if file
                .metadata()
                .is_ok_and(|meta| meta.len() > max_bytes as u64)
            {
                return Err(Error::InputTooLarge { max_bytes });
            }
            read_capped(file, max_bytes)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_ok() {
        let res = read_capped(&b""[..], DEFAULT_MAX_BYTES).unwrap();
        assert_eq!(res, "");
    }

    #[test]
    fn exact_cap_ok() {
        let res = read_capped(&b"12345"[..], 5).unwrap();
        assert_eq!(res, "12345");
    }

    #[test]
    fn oversized_input_rejected() {
        let err = read_capped(&b"123456"[..], 5).unwrap_err();
        assert!(matches!(err, Error::InputTooLarge { max_bytes: 5 }));
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn invalid_utf8_rejected() {
        let err = read_capped(&[0xff, 0xfe, 0xfd][..], DEFAULT_MAX_BYTES).unwrap_err();
        assert!(matches!(err, Error::InvalidUtf8));
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn missing_file_returns_io_error() {
        let err = read_input(
            Some(Path::new("/nonexistent/llmcheck_missing_file.json")),
            DEFAULT_MAX_BYTES,
        )
        .unwrap_err();
        assert!(matches!(err, Error::Io(_)));
        assert_eq!(err.exit_code(), 2);
    }
}
