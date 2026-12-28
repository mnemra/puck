//! R16's open-and-read rules (`docs/specs/2026-10-16-puck-home.md`), as the
//! puck-config spec adopts them for every config file it reads: the resolver's
//! DS-1 (R-2) and R-9's DS-2. This module reads no environment variable.

use std::fs;
use std::io::{self, Read as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

/// R16's size cap, and the read's: 64 KiB, taking one byte more to see an excess.
pub(crate) const READ_MAX: u64 = 64 * 1024;

/// Why a file could not be read as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ReadFailure {
    /// A read error: not a regular file, over the cap, or any other I/O error
    /// (EACCES included).
    Unreadable(String),
    /// A content error: the bytes are not UTF-8. `line` is where the valid
    /// prefix ends.
    InvalidUtf8 { line: usize },
}

/// R16's read: at most `max` plus one byte are taken from `reader`, and more
/// than `max` is a read error. This is the cap's one enforcement,
/// kept apart from the file so a test can hand it a reader longer than any size
/// a `stat` would have reported.
fn read_capped(reader: &mut impl io::Read, max: u64) -> Result<Vec<u8>, ReadFailure> {
    let mut bytes = Vec::new();
    reader
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|err| ReadFailure::Unreadable(err.to_string()))?;
    if bytes.len() as u64 > max {
        return Err(ReadFailure::Unreadable(format!("larger than {max} bytes")));
    }
    Ok(bytes)
}

/// Reads `path` as R16 does. NotFound and ENOTDIR are `Ok(None)`, absent. The
/// file is opened `O_NONBLOCK` so a FIFO with no writer cannot block the open,
/// and typed by `fstat` on that handle, never by an `lstat` before it.
pub(crate) fn read_text(path: &Path) -> Result<Option<String>, ReadFailure> {
    read_text_capped(path, READ_MAX)
}

/// [`read_text`] with another cap, for a file that is not a config file.
pub(crate) fn read_text_capped(path: &Path, max: u64) -> Result<Option<String>, ReadFailure> {
    let mut handle = match fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
    {
        Ok(handle) => handle,
        Err(err)
            if err.kind() == io::ErrorKind::NotFound
                || err.raw_os_error() == Some(libc::ENOTDIR) =>
        {
            return Ok(None);
        }
        Err(err) => return Err(ReadFailure::Unreadable(err.to_string())),
    };
    let meta = handle
        .metadata()
        .map_err(|err| ReadFailure::Unreadable(err.to_string()))?;
    if !meta.is_file() {
        return Err(ReadFailure::Unreadable("not a regular file".to_string()));
    }
    let bytes = read_capped(&mut handle, max)?;
    match String::from_utf8(bytes) {
        Ok(text) => Ok(Some(text)),
        Err(err) => {
            let good = err.utf8_error().valid_up_to();
            let line = err
                .as_bytes()
                .get(..good)
                .map_or(1, |head| head.iter().filter(|&&b| b == b'\n').count() + 1);
            Err(ReadFailure::InvalidUtf8 { line })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    /// A reader that counts the bytes taken from it and has no length to report.
    struct Counting {
        left: u64,
        taken: u64,
    }

    impl Read for Counting {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = buf
                .len()
                .min(usize::try_from(self.left).unwrap_or(usize::MAX));
            buf[..n].fill(b'a');
            self.left -= n as u64;
            self.taken += n as u64;
            Ok(n)
        }
    }

    /// R16 / R-2: the 64 KiB cap is enforced on the read, whatever size a
    /// `stat` reported: a source of 64 KiB reads, one byte more is a read error,
    /// and a source far longer is refused after taking at most 64 KiB plus one
    /// byte (the read is bounded, not merely checked afterwards).
    #[test]
    fn r2_the_cap_is_enforced_on_the_read_not_on_a_reported_size() {
        let mut at_cap = Counting {
            left: READ_MAX,
            taken: 0,
        };
        assert_eq!(
            read_capped(&mut at_cap, READ_MAX).map(|b| b.len() as u64),
            Ok(READ_MAX)
        );

        for extra in [1, 2, 4096, 10 * READ_MAX] {
            let mut over = Counting {
                left: READ_MAX + extra,
                taken: 0,
            };
            assert_eq!(
                read_capped(&mut over, READ_MAX),
                Err(ReadFailure::Unreadable(format!(
                    "larger than {READ_MAX} bytes"
                ))),
                "extra {extra}"
            );
            assert_eq!(over.taken, READ_MAX + 1, "extra {extra}: bytes taken");
        }
    }
}
