//! R-2, R-3 (`docs/specs/2026-11-19-puck-config.md`): the one resolver every
//! puck surface reads registry settings through.
//!
//! The list of files is a parameter of [`resolve`] and of nothing else (R-3).
//! This module reads no environment variable but `HOME`, and opens no file but
//! the ones its caller lists.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::config_read::{ReadFailure, read_text};
use crate::config_registry::{DS1, Kind, REGISTRY, Row, Value};
use crate::escape::{escaped, line_at, line_of};

/// A file the caller lists: its identity (what a row's `file` names) and where
/// it lives. `path: None` means there is nowhere to look (an unusable `HOME`),
/// which reads as absent.
#[derive(Debug, Clone)]
pub(crate) struct ListedFile {
    pub(crate) name: &'static str,
    pub(crate) path: Option<PathBuf>,
}

/// Where an effective value came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Source {
    File(PathBuf),
    BuiltInDefault,
    NotSet,
}

/// One row's effective value: `None` only when the row has no default and no
/// file set it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Setting {
    pub(crate) key: &'static str,
    pub(crate) value: Option<Value>,
    pub(crate) source: Source,
}

/// Every row's effective value, in registry order. Exists only when no listed
/// file had an error (R-2: an error anywhere suppresses every row).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Resolved {
    pub(crate) settings: Vec<Setting>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ErrorKind {
    /// R-2's content errors: exit 2 `puck-config-invalid`.
    Content,
    /// R-2's read errors: exit 3 `operational-failure`.
    Read,
}

/// R-2's error: the file, the line where there is one, the setting where there
/// is one, and the cause. `key` and `cause` are stored already escaped as R16
/// escapes (control bytes only), and the fields are private, so no consumer can
/// reach raw file text through them or through [`fmt::Display`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolveError {
    kind: ErrorKind,
    path: PathBuf,
    line: Option<usize>,
    key: Option<String>,
    cause: String,
}

impl ResolveError {
    pub(crate) fn kind(&self) -> ErrorKind {
        self.kind
    }

    /// The setting, escaped.
    pub(crate) fn key(&self) -> Option<&str> {
        self.key.as_deref()
    }
}

impl fmt::Display for ResolveError {
    /// Content: `<path>:<line> <cause>`, as `puck home`'s refusal has it. Read:
    /// `reading <path>: <cause>`. Control bytes anywhere in it are escaped (R16),
    /// so a hostile key or path can neither drive the terminal nor start a
    /// second stderr line.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.path.display();
        let text = match (self.kind, self.line) {
            (ErrorKind::Read, _) => format!("reading {path}: {}", self.cause),
            (ErrorKind::Content, Some(line)) => format!("{path}:{line} {}", self.cause),
            (ErrorKind::Content, None) => format!("{path} {}", self.cause),
        };
        f.write_str(&escaped(&text))
    }
}

impl std::error::Error for ResolveError {}

impl ResolveError {
    fn read(path: &Path, cause: impl fmt::Display) -> Self {
        Self {
            kind: ErrorKind::Read,
            path: path.to_path_buf(),
            line: None,
            key: None,
            cause: escaped(&cause.to_string()),
        }
    }

    fn content(path: &Path, line: usize, key: Option<&str>, cause: String) -> Self {
        Self {
            kind: ErrorKind::Content,
            path: path.to_path_buf(),
            line: Some(line),
            key: key.map(escaped),
            cause: escaped(&cause),
        }
    }
}

const PLUGIN: &str = env!("PUCK_PLUGIN_NAME");

/// `$HOME/.config/<plugin>/home.toml` (DS-1), or `None` when `home` is unset,
/// empty or relative: a relative one would make the setting depend on the cwd.
pub(crate) fn ds1_path_from(home: Option<OsString>) -> Option<PathBuf> {
    let home = PathBuf::from(home?);
    home.is_absolute()
        .then(|| home.join(".config").join(PLUGIN).join(DS1))
}

/// The closed file list: DS-1 alone, located from the process's `HOME`.
/// The raw OS string, not a UTF-8 one: a non-UTF-8 `HOME` is still a path.
pub(crate) fn home_files() -> Vec<ListedFile> {
    vec![ListedFile {
        name: DS1,
        path: ds1_path_from(std::env::var_os("HOME")),
    }]
}

/// A listed file that exists and parsed.
struct Loaded<'a> {
    name: &'static str,
    path: &'a Path,
    text: String,
    table: toml::Table,
}

/// Reads and parses one listed file by R16's rules (`config_read`): a read
/// error is [`ErrorKind::Read`]; invalid UTF-8 and a syntax error are content
/// errors.
fn load(file: &ListedFile) -> Result<Option<Loaded<'_>>, ResolveError> {
    let Some(path) = file.path.as_deref() else {
        return Ok(None);
    };
    let text = match read_text(path) {
        Ok(Some(text)) => text,
        Ok(None) => return Ok(None),
        Err(ReadFailure::Unreadable(cause)) => return Err(ResolveError::read(path, cause)),
        Err(ReadFailure::InvalidUtf8 { line }) => {
            return Err(ResolveError::content(
                path,
                line,
                None,
                "not valid UTF-8".to_string(),
            ));
        }
    };
    let table: toml::Table = text.parse().map_err(|err: toml::de::Error| {
        let line = err.span().map_or(1, |span| line_at(&text, span.start));
        ResolveError::content(path, line, None, err.message().to_string())
    })?;
    Ok(Some(Loaded {
        name: file.name,
        path,
        text,
        table,
    }))
}

/// The value a row admits, or the cause it does not.
fn admit(row: &Row, found: &toml::Value) -> Result<Value, String> {
    let key = &row.key;
    match (row.kind, found) {
        (Kind::Boolean, toml::Value::Boolean(b)) => Ok(Value::Boolean(*b)),
        (Kind::Boolean, _) => Err(format!("`{key}` must be a boolean")),
        (Kind::Integer { min, max }, toml::Value::Integer(n)) => {
            if (min..=max).contains(n) {
                Ok(Value::Integer(*n))
            } else {
                Err(format!("`{key}` is {n}, outside its bounds {min} to {max}"))
            }
        }
        (Kind::Integer { .. }, _) => Err(format!("`{key}` must be an integer")),
    }
}

/// R-3's first check: a key in two listed files, whatever the key is, names both
/// files and the key. It runs before any unknown-key refusal.
fn first_duplicate(loaded: &[Loaded<'_>]) -> Option<ResolveError> {
    for (j, later) in loaded.iter().enumerate() {
        for key in later.table.keys() {
            let earlier = loaded
                .iter()
                .take(j)
                .find(|candidate| candidate.table.contains_key(key));
            if let Some(earlier) = earlier {
                let cause = format!(
                    "`{key}` is set in both {} and {}",
                    earlier.path.display(),
                    later.path.display()
                );
                return Some(ResolveError::content(
                    later.path,
                    line_of(&later.text, key),
                    Some(key),
                    cause,
                ));
            }
        }
    }
    None
}

/// One file's keys, judged: each key's admitted value, or the first (by line)
/// error: an unknown key, a registry key in a file other than its row's (R-3),
/// or a value its row does not admit.
fn check_file(
    rows: &[Row],
    files: &[ListedFile],
    file: &Loaded<'_>,
) -> Result<Vec<(&'static str, Value)>, ResolveError> {
    let mut admitted = Vec::new();
    let mut errors = Vec::new();
    for (key, found) in &file.table {
        let line = line_of(&file.text, key);
        let Some(row) = rows.iter().find(|row| row.key == key) else {
            let cause = format!("unknown key `{key}`");
            errors.push(ResolveError::content(file.path, line, Some(key), cause));
            continue;
        };
        if row.file != file.name {
            let home = files
                .iter()
                .find(|f| f.name == row.file)
                .and_then(|f| f.path.as_deref().map(|p| p.display().to_string()))
                .unwrap_or_else(|| row.file.to_string());
            let cause = format!(
                "`{key}` is set in {}, but its row belongs in {home}",
                file.path.display()
            );
            errors.push(ResolveError::content(file.path, line, Some(key), cause));
            continue;
        }
        match admit(row, found) {
            Ok(value) => admitted.push((row.key, value)),
            Err(cause) => errors.push(ResolveError::content(file.path, line, Some(key), cause)),
        }
    }
    match errors.into_iter().min_by_key(|err| err.line) {
        Some(err) => Err(err),
        None => Ok(admitted),
    }
}

/// Resolves `rows` against `files`. Every file is read before any is judged, so
/// a read error or a syntax error anywhere is reported first; then R-3's
/// duplicate check; then each file's keys. On any error no row is returned
/// (R-2): there is no default in place of a value that could not be read.
pub(crate) fn resolve(rows: &[Row], files: &[ListedFile]) -> Result<Resolved, ResolveError> {
    let mut loaded = Vec::new();
    for file in files {
        if let Some(found) = load(file)? {
            loaded.push(found);
        }
    }
    if let Some(err) = first_duplicate(&loaded) {
        return Err(err);
    }
    // (row's file, key, value, path of the file that set it)
    let mut set: Vec<(&'static str, &'static str, Value, &Path)> = Vec::new();
    for file in &loaded {
        for (key, value) in check_file(rows, files, file)? {
            set.push((file.name, key, value, file.path));
        }
    }
    let settings = rows
        .iter()
        .map(|row| {
            let from_file = set
                .iter()
                .find(|(name, key, _, _)| *name == row.file && *key == row.key);
            match (from_file, row.default) {
                (Some((_, _, value, path)), _) => Setting {
                    key: row.key,
                    value: Some(*value),
                    source: Source::File(path.to_path_buf()),
                },
                (None, Some(default)) => Setting {
                    key: row.key,
                    value: Some(default),
                    source: Source::BuiltInDefault,
                },
                (None, None) => Setting {
                    key: row.key,
                    value: None,
                    source: Source::NotSet,
                },
            }
        })
        .collect();
    Ok(Resolved { settings })
}

/// The registry against DS-1.
pub(crate) fn resolve_default() -> Result<Resolved, ResolveError> {
    resolve(REGISTRY, &home_files())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;

    use tempfile::TempDir;

    use super::*;
    use crate::config_registry::{DS1, Kind, REGISTRY};

    const PLUGIN: &str = env!("PUCK_PLUGIN_NAME");
    const OTHER: &str = "other.toml";

    fn listed(name: &'static str, path: &Path) -> ListedFile {
        ListedFile {
            name,
            path: Some(path.to_path_buf()),
        }
    }

    /// Writes `content` as `<dir>/<name>` and lists it under `name`.
    fn put(dir: &TempDir, name: &'static str, content: &[u8]) -> ListedFile {
        let path = dir.path().join(name);
        fs::write(&path, content).unwrap();
        listed(name, &path)
    }

    /// Like [`put`], in a directory that is not a `TempDir` root.
    fn put_at(dir: &Path, name: &'static str, content: &[u8]) -> ListedFile {
        let path = dir.join(name);
        fs::write(&path, content).unwrap();
        listed(name, &path)
    }

    fn setting(r: &Resolved, key: &str) -> Option<Setting> {
        r.settings.iter().find(|s| s.key == key).cloned()
    }

    fn value_of(r: &Resolved, key: &str) -> Option<Value> {
        setting(r, key).and_then(|s| s.value)
    }

    /// The Data Model's four keys, with whether each is a boolean: the test's
    /// own copy, so a missing or extra registry row fails here.
    const KEYS: [(&str, bool); 4] = [
        ("maintain_project_working_dir", true),
        ("stash_stops", false),
        ("stash_disable", true),
        ("resume_guard_disable", true),
    ];

    fn is_root() -> bool {
        // SAFETY: geteuid has no preconditions and cannot fail.
        unsafe { libc::geteuid() == 0 }
    }

    /// Seeded xorshift: a generated input the author did not pick, repeatable.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
    }

    /// A generated string whose first character is not `/`, over letters and
    /// the separators and dots a relative path is made of.
    fn non_absolute(rng: &mut Rng) -> String {
        const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz/.~";
        let len = 1 + (rng.next() % 12) as usize;
        (0..len)
            .map(|i| {
                loop {
                    let c = char::from(CHARS[(rng.next() % CHARS.len() as u64) as usize]);
                    if i > 0 || c != '/' {
                        break c;
                    }
                }
            })
            .collect()
    }

    /// `n` bytes ending in the line `stash_stops = 5`, the rest one comment line.
    fn file_of_size(n: usize) -> Vec<u8> {
        let tail = b"stash_stops = 5\n";
        let pad = n - tail.len();
        let mut bytes = Vec::with_capacity(n);
        bytes.push(b'#');
        bytes.extend(std::iter::repeat_n(b'a', pad - 2));
        bytes.push(b'\n');
        bytes.extend_from_slice(tail);
        assert_eq!(bytes.len(), n, "fixture size");
        bytes
    }

    // ---- R-2: the read rules --------------------------------------------------

    /// R-2 criterion 1, as a property over file size: a regular file of at most
    /// 64 KiB reads, one byte more is a read error, whatever the size between.
    #[test]
    fn r2_file_size_reads_up_to_64_kib_and_is_a_read_error_over() {
        let mut sizes = vec![18, 100, 65_535, 65_536, 65_537, 65_538, 70_000];
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        for _ in 0..12 {
            sizes.push(18 + (rng.next() % 70_000) as usize);
        }
        for n in sizes {
            let dir = TempDir::new().unwrap();
            let file = put(&dir, DS1, &file_of_size(n));
            let path = file.path.clone().unwrap();
            let got = resolve(REGISTRY, &[file]);
            if n <= 65_536 {
                let r = got.unwrap_or_else(|e| panic!("size {n} must read: {e:?}"));
                assert_eq!(
                    setting(&r, "stash_stops"),
                    Some(Setting {
                        key: "stash_stops",
                        value: Some(Value::Integer(5)),
                        source: Source::File(path),
                    }),
                    "size {n}"
                );
            } else {
                let err = got.expect_err("over 64 KiB is a read error");
                assert_eq!(err.kind, ErrorKind::Read, "size {n}");
            }
        }
    }

    /// R-2 criterion 1 (type half): a directory is a read error, not content.
    /// The FIFO case is not here: an in-crate open has no deadline, so a dropped
    /// `O_NONBLOCK` would hang `cargo test`. `tests/config.rs`
    /// `r2_a_fifo_at_ds1_exits_3_without_blocking` is the bounded oracle.
    #[test]
    fn r2_a_directory_is_a_read_error() {
        let dir = TempDir::new().unwrap();
        let as_dir = dir.path().join("d");
        fs::create_dir(&as_dir).unwrap();
        let err = resolve(REGISTRY, &[listed(DS1, &as_dir)]).expect_err("directory");
        assert_eq!(err.kind, ErrorKind::Read);
    }

    /// R-2: EACCES is a read error, not an absent file.
    #[test]
    fn r2_an_unreadable_file_is_a_read_error() {
        if is_root() {
            println!("skipped: running as root");
            return;
        }
        let dir = TempDir::new().unwrap();
        let file = put(&dir, DS1, b"stash_stops = 5\n");
        let path = file.path.clone().unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        let err = resolve(REGISTRY, &[file]).expect_err("mode 000");
        assert_eq!(err.kind, ErrorKind::Read);
        assert_eq!(err.path, path);
    }

    /// R-2: NotFound and ENOTDIR read as absent, so every row is at its
    /// built-in default or `not set`; a listed file with no path does too.
    #[test]
    fn r2_not_found_enotdir_and_no_path_read_as_absent() {
        let dir = TempDir::new().unwrap();
        let regular = dir.path().join("plain");
        fs::write(&regular, b"x").unwrap();
        let cases = [
            listed(DS1, &dir.path().join("missing.toml")),
            listed(DS1, &regular.join("home.toml")),
            ListedFile {
                name: DS1,
                path: None,
            },
        ];
        for file in cases {
            let r = resolve(REGISTRY, std::slice::from_ref(&file))
                .unwrap_or_else(|e| panic!("{file:?} must read as absent: {e:?}"));
            assert_eq!(r.settings.len(), KEYS.len(), "{file:?}");
            let got: Vec<_> = r
                .settings
                .iter()
                .map(|s| (s.key, s.value, s.source.clone()))
                .collect();
            let want = vec![
                ("maintain_project_working_dir", None, Source::NotSet),
                (
                    "stash_stops",
                    Some(Value::Integer(12)),
                    Source::BuiltInDefault,
                ),
                (
                    "stash_disable",
                    Some(Value::Boolean(false)),
                    Source::BuiltInDefault,
                ),
                (
                    "resume_guard_disable",
                    Some(Value::Boolean(false)),
                    Source::BuiltInDefault,
                ),
            ];
            assert_eq!(got, want, "{file:?}");
        }
    }

    /// R-2 criterion 3 (the pure half): `HOME` unset, empty or relative locates
    /// nothing, whatever it holds; an absolute one locates DS-1, whatever follows the `/`.
    #[test]
    fn r2_home_forms_locate_ds1_only_when_absolute() {
        assert_eq!(ds1_path_from(None), None);
        assert_eq!(ds1_path_from(Some(OsString::new())), None);
        let mut rng = Rng(0xD1B5_4A32_D192_ED03);
        for _ in 0..200 {
            let mut s = non_absolute(&mut rng);
            assert_eq!(ds1_path_from(Some(OsString::from(&s))), None, "{s}");
            s.insert(0, '/');
            assert_eq!(
                ds1_path_from(Some(OsString::from(&s))),
                Some(PathBuf::from(format!("{s}/.config/{PLUGIN}/home.toml"))),
                "{s}"
            );
        }
        assert_eq!(ds1_path_from(Some(OsString::from("."))), None);
        assert_eq!(ds1_path_from(Some(OsString::from("~"))), None);
    }

    /// R-2 criterion 2: an error anywhere in the file is an error for every
    /// setting: no rows come back, and the error names the line and the key.
    #[test]
    fn r2_an_error_anywhere_in_the_file_suppresses_every_row() {
        let dir = TempDir::new().unwrap();
        let file = put(&dir, DS1, b"# c\nstash_stops = 5\nother = true\n");
        let path = file.path.clone().unwrap();
        let err = resolve(REGISTRY, &[file]).expect_err("unknown key");
        assert_eq!(err.kind, ErrorKind::Content);
        assert_eq!(err.path, path);
        assert_eq!(err.line, Some(3));
        assert_eq!(err.key.as_deref(), Some("other"));
    }

    /// R-2: invalid UTF-8 reports the line where the valid prefix ends; a
    /// syntax error reports its line; both are content errors.
    #[test]
    fn r2_invalid_utf8_and_syntax_errors_are_content_errors_with_a_line() {
        let dir = TempDir::new().unwrap();
        let utf8 = put(&dir, DS1, b"# a\n# b\n\xff\n");
        let err = resolve(REGISTRY, &[utf8]).expect_err("utf-8");
        assert_eq!((err.kind, err.line), (ErrorKind::Content, Some(3)));
        assert!(err.cause.contains("UTF-8"), "{err:?}");

        let dir = TempDir::new().unwrap();
        let syntax = put(&dir, DS1, b"# a\nstash_stops = @\n");
        let err = resolve(REGISTRY, &[syntax]).expect_err("syntax");
        assert_eq!((err.kind, err.line), (ErrorKind::Content, Some(2)));
    }

    /// R-2: control bytes in a key the error echoes are escaped, so the text
    /// holds none and cannot start a second stderr line.
    #[test]
    fn r2_error_text_escapes_control_bytes() {
        let dir = TempDir::new().unwrap();
        let file = put(&dir, DS1, b"\"a\\u001b[2Jb\" = true\n");
        let err = resolve(REGISTRY, &[file]).expect_err("unknown key");
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(!text.chars().any(char::is_control), "{text:?}");
        assert!(text.contains("\\u{1b}"), "{text:?}");
    }

    /// R-2 criterion 4: a synthetic integer row bounded 0 to 5 refuses 6 with an
    /// error naming the key and both bounds, and takes 5 (and the lower bound).
    #[test]
    fn r2_an_integer_outside_its_rows_bounds_is_a_content_error() {
        let rows = [Row {
            key: "bounded",
            kind: Kind::Integer { min: 0, max: 5 },
            default: None,
            file: DS1,
        }];
        let dir = TempDir::new().unwrap();
        let six = put(&dir, DS1, b"bounded = 6\n");
        let err = resolve(&rows, &[six]).expect_err("6 is out of bounds");
        assert_eq!(err.kind, ErrorKind::Content);
        assert_eq!(err.key.as_deref(), Some("bounded"));
        // The cause alone: the full text also holds the temp path's digits.
        assert!(err.cause.contains("`bounded`"), "{}", err.cause);
        assert!(err.cause.contains("0 to 5"), "{}", err.cause);

        for (src, want) in [("bounded = 5\n", 5), ("bounded = 0\n", 0)] {
            let dir = TempDir::new().unwrap();
            let file = put(&dir, DS1, src.as_bytes());
            let r = resolve(&rows, &[file]).unwrap_or_else(|e| panic!("{src}: {e:?}"));
            assert_eq!(value_of(&r, "bounded"), Some(Value::Integer(want)), "{src}");
        }
        let dir = TempDir::new().unwrap();
        let neg = put(&dir, DS1, b"bounded = -1\n");
        let err = resolve(&rows, &[neg]).expect_err("-1 is below the bound");
        assert_eq!(err.kind, ErrorKind::Content);
        assert!(err.cause.contains("0 to 5"), "{}", err.cause);
    }

    // ---- R-1: the value type at the file ------------------------------------

    /// R-1 criterion 2 (resolver half): line 3 setting each key to the string
    /// `"1"` is a content error on line 3 naming the key.
    #[test]
    fn r1_a_string_for_each_key_is_a_content_error_on_line_3() {
        for (key, _) in KEYS {
            let dir = TempDir::new().unwrap();
            let file = put(&dir, DS1, format!("# c\n\n{key} = \"1\"\n").as_bytes());
            let path = file.path.clone().unwrap();
            let err = resolve(REGISTRY, &[file]).expect_err(key);
            assert_eq!(err.kind, ErrorKind::Content, "{key}");
            assert_eq!(err.line, Some(3), "{key}");
            assert_eq!(err.key.as_deref(), Some(key));
            let text = err.to_string();
            assert!(
                text.starts_with(&format!("{}:3 ", path.display())),
                "{text}"
            );
            assert!(text.contains(key), "{text}");
        }
    }

    /// R-1 as a property over (key, literal): every TOML literal a row's kind
    /// does not admit is refused naming the key; every admitted one is taken.
    #[test]
    fn r1_each_row_admits_exactly_its_kind() {
        let bools = ["true", "false"];
        let ints = [
            "0",
            "7",
            "-5",
            "9223372036854775807",
            "-9223372036854775808",
        ];
        let others = ["\"x\"", "1.5", "[1]", "{ a = 1 }", "1979-05-27", "'1'"];
        for (key, is_bool) in KEYS {
            let (admitted, refused): (Vec<&str>, Vec<&str>) = if is_bool {
                (
                    bools.to_vec(),
                    ints.iter().chain(others.iter()).copied().collect(),
                )
            } else {
                (
                    ints.to_vec(),
                    bools.iter().chain(others.iter()).copied().collect(),
                )
            };
            for lit in admitted {
                let dir = TempDir::new().unwrap();
                let file = put(&dir, DS1, format!("{key} = {lit}\n").as_bytes());
                let r = resolve(REGISTRY, &[file]).unwrap_or_else(|e| panic!("{lit}: {e:?}"));
                assert!(
                    matches!(setting(&r, key).map(|s| s.source), Some(Source::File(_))),
                    "{key} = {lit}"
                );
            }
            for lit in refused {
                let dir = TempDir::new().unwrap();
                let file = put(&dir, DS1, format!("{key} = {lit}\n").as_bytes());
                let err = resolve(REGISTRY, &[file]).expect_err(lit);
                assert_eq!(err.kind, ErrorKind::Content, "{key} = {lit}");
                assert_eq!(err.key.as_deref(), Some(key), "{key} = {lit}");
            }
        }
    }

    /// A set key is effective, with DS-1's path as its source; the others keep
    /// their default or `not set` (the other half of the property above).
    #[test]
    fn r2_a_set_key_names_its_file_and_the_rest_keep_their_defaults() {
        let dir = TempDir::new().unwrap();
        let file = put(&dir, DS1, b"stash_disable = true\n");
        let path = file.path.clone().unwrap();
        let r = resolve(REGISTRY, &[file]).unwrap();
        assert_eq!(
            setting(&r, "stash_disable"),
            Some(Setting {
                key: "stash_disable",
                value: Some(Value::Boolean(true)),
                source: Source::File(path),
            })
        );
        assert_eq!(
            setting(&r, "stash_stops"),
            Some(Setting {
                key: "stash_stops",
                value: Some(Value::Integer(12)),
                source: Source::BuiltInDefault,
            })
        );
        assert_eq!(
            setting(&r, "maintain_project_working_dir"),
            Some(Setting {
                key: "maintain_project_working_dir",
                value: None,
                source: Source::NotSet,
            })
        );
    }

    // ---- R-3: the file list ---------------------------------------------------

    /// R-3 criterion 1: a key in two files is a duplicate naming both files and
    /// the key, and it is reported before an unknown key in the second file.
    #[test]
    fn r3_a_key_in_two_files_is_a_duplicate_reported_before_an_unknown_key() {
        let dir = TempDir::new().unwrap();
        let a = put(&dir, DS1, b"stash_stops = 5\n");
        let b = put(&dir, OTHER, b"stash_stops = 6\n");
        let (pa, pb) = (a.path.clone().unwrap(), b.path.clone().unwrap());
        let err = resolve(REGISTRY, &[a, b]).expect_err("duplicate");
        let text = err.to_string();
        assert_eq!(err.kind, ErrorKind::Content);
        assert_eq!(err.key.as_deref(), Some("stash_stops"));
        for want in [
            pa.display().to_string(),
            pb.display().to_string(),
            "stash_stops".into(),
        ] {
            assert!(text.contains(&want), "{want} missing from {text}");
        }

        let dir = TempDir::new().unwrap();
        let a = put(&dir, DS1, b"stash_stops = 5\n");
        // `zzz` on line 1, above the duplicate: an unknown-key pass run first
        // (or alone) would report it.
        let b = put(&dir, OTHER, b"zzz = 1\nstash_stops = 6\n");
        let err = resolve(REGISTRY, &[a, b]).expect_err("duplicate before unknown");
        assert_eq!(err.key.as_deref(), Some("stash_stops"), "{err:?}");
        assert!(err.cause.contains("is set in both"), "{}", err.cause);
        assert!(!err.cause.contains("zzz"), "{}", err.cause);

        // A key that is not in the registry at all, in both files, is still a
        // duplicate, not an unknown key.
        let dir = TempDir::new().unwrap();
        let a = put(&dir, DS1, b"zzz = 1\n");
        let b = put(&dir, OTHER, b"zzz = 2\n");
        let err = resolve(REGISTRY, &[a, b]).expect_err("duplicate unknown key");
        assert_eq!(err.key.as_deref(), Some("zzz"), "{err:?}");
        assert!(err.cause.contains("is set in both"), "{}", err.cause);
        assert!(!err.cause.contains("unknown key"), "{}", err.cause);
    }

    /// R-3 criterion 2, the positive control: one file holding the key is no
    /// duplicate.
    #[test]
    fn r3_one_file_holding_a_key_is_no_duplicate() {
        let dir = TempDir::new().unwrap();
        let a = put(&dir, DS1, b"stash_stops = 5\n");
        let r = resolve(REGISTRY, &[a]).unwrap();
        assert_eq!(value_of(&r, "stash_stops"), Some(Value::Integer(5)));
    }

    /// R-3 criterion 3: a registry key in a file other than its row's is a
    /// content error naming the key and both files.
    #[test]
    fn r3_a_key_in_a_file_other_than_its_rows_is_a_content_error() {
        let dir = TempDir::new().unwrap();
        let a = put(&dir, DS1, b"# nothing here\n");
        let b = put(&dir, OTHER, b"stash_stops = 5\n");
        let (pa, pb) = (a.path.clone().unwrap(), b.path.clone().unwrap());
        let err = resolve(REGISTRY, &[a, b]).expect_err("wrong file");
        let text = err.to_string();
        assert_eq!(err.kind, ErrorKind::Content);
        assert_eq!(err.key.as_deref(), Some("stash_stops"));
        for want in [
            pa.display().to_string(),
            pb.display().to_string(),
            "stash_stops".into(),
        ] {
            assert!(text.contains(&want), "{want} missing from {text}");
        }
    }

    /// An unknown key alone, with no cross-file clash, is still refused. (The
    /// order against the cross-file checks is pinned by the duplicate test.)
    #[test]
    fn r3_an_unknown_key_alone_is_still_refused() {
        let dir = TempDir::new().unwrap();
        let a = put(&dir, DS1, b"zzz = 1\n");
        let err = resolve(REGISTRY, &[a]).expect_err("unknown");
        assert_eq!((err.kind, err.line), (ErrorKind::Content, Some(1)));
        assert_eq!(err.key.as_deref(), Some("zzz"));
    }

    /// R-16: the reported error is the one on the lowest line, not the first in
    /// the table's key order (`toml` iterates alphabetically: `aaa` before `zzz`).
    #[test]
    fn r2_the_reported_error_is_the_one_on_the_lowest_line() {
        let dir = TempDir::new().unwrap();
        let a = put(&dir, DS1, b"zzz = 1\naaa = 1\n");
        let err = resolve(REGISTRY, &[a]).expect_err("two unknown keys");
        assert_eq!((err.line, err.key.as_deref()), (Some(1), Some("zzz")));
    }

    /// W2: `key` and `cause` are stored escaped, so no consumer holds raw file
    /// text: a key with a control byte reaches them, `Display` and the stash
    /// state's message as text with none.
    #[test]
    fn r2_key_and_cause_are_escaped_where_they_are_stored() {
        let dir = TempDir::new().unwrap();
        let file = put(&dir, DS1, b"\"a\\u001b[2Jb\" = true\n");
        let err = resolve(REGISTRY, &[file]).expect_err("unknown key");
        let key = err.key().unwrap();
        assert_eq!(key, "a\\u{1b}[2Jb");
        assert!(!err.cause.chars().any(char::is_control), "{:?}", err.cause);
        assert!(err.cause.contains(key), "{:?}", err.cause);

        // A second hostile source: control bytes in the path itself.
        let dir = TempDir::new().unwrap();
        let odd = dir.path().join("a\nb");
        fs::create_dir(&odd).unwrap();
        let file = put_at(&odd, DS1, b"\"x\\ty\" = true\n");
        let err = resolve(REGISTRY, &[file]).expect_err("unknown key");
        assert!(!err.to_string().chars().any(char::is_control), "{err}");
        assert!(!err.cause.chars().any(char::is_control), "{:?}", err.cause);
    }
}
