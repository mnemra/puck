//! R-9 (`docs/specs/2026-11-19-puck-config.md`): the one narrow reader that
//! decides whether brain is set up, from DS-2 (`$HOME/.config/puck/brain.toml`)
//! and a `stat` of the database it names. It reads no environment variable but
//! `HOME`, never opens the database, and never writes DS-2.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::PathBuf;

use crate::config_read::{ReadFailure, read_text};
use crate::escape::{escaped, line_at};

/// R-9's closed list of reason ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reason {
    NoUsableHome,
    BrainConfigAbsent,
    BrainConfigUnreadable,
    BrainConfigUnparseable,
    DatabasePathMissing,
    DatabasePathRelative,
    DatabaseNotFound,
    DatabasePathUnreadable,
    DatabaseNotAFile,
}

impl Reason {
    /// Every reason, in R-9's order; the tests walk it.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 9] = [
        Self::NoUsableHome,
        Self::BrainConfigAbsent,
        Self::BrainConfigUnreadable,
        Self::BrainConfigUnparseable,
        Self::DatabasePathMissing,
        Self::DatabasePathRelative,
        Self::DatabaseNotFound,
        Self::DatabasePathUnreadable,
        Self::DatabaseNotAFile,
    ];

    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::NoUsableHome => "no-usable-home",
            Self::BrainConfigAbsent => "brain-config-absent",
            Self::BrainConfigUnreadable => "brain-config-unreadable",
            Self::BrainConfigUnparseable => "brain-config-unparseable",
            Self::DatabasePathMissing => "database-path-missing",
            Self::DatabasePathRelative => "database-path-relative",
            Self::DatabaseNotFound => "database-not-found",
            Self::DatabasePathUnreadable => "database-path-unreadable",
            Self::DatabaseNotAFile => "database-not-a-file",
        }
    }
}

/// R-9's verdict. The detail (paths, causes, a line number, escaped as R16
/// escapes) goes only where R-11 lets it, never into model text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    SetUp { database: PathBuf },
    NotSetUp { reason: Reason, detail: String },
}

fn not_set_up(reason: Reason, detail: impl AsRef<str>) -> Verdict {
    Verdict::NotSetUp {
        reason,
        detail: escaped(detail.as_ref()),
    }
}

/// `$HOME/.config/puck/brain.toml`, the literal path (never `<plugin>`), or
/// `None` when `home` is unset, empty or relative.
fn ds2_path(home: Option<OsString>) -> Option<PathBuf> {
    let home = PathBuf::from(home?);
    home.is_absolute()
        .then(|| home.join(".config").join("puck").join("brain.toml"))
}

/// The verdict for a given `HOME` value: set up only when `[database].path` is
/// an absolute string and `stat` finds a regular file there. Neither `--db` nor
/// `BRAIN_DB_PATH` is applied, the database is never opened, and DS-2 is never
/// written.
pub(crate) fn verdict_from(home: Option<OsString>) -> Verdict {
    let Some(ds2) = ds2_path(home) else {
        return not_set_up(Reason::NoUsableHome, "HOME is unset, empty or relative");
    };
    let text = match read_text(&ds2) {
        Ok(Some(text)) => text,
        Ok(None) => return not_set_up(Reason::BrainConfigAbsent, ds2.display().to_string()),
        Err(ReadFailure::Unreadable(cause)) => {
            return not_set_up(
                Reason::BrainConfigUnreadable,
                format!("reading {}: {cause}", ds2.display()),
            );
        }
        Err(ReadFailure::InvalidUtf8 { line }) => {
            return not_set_up(
                Reason::BrainConfigUnparseable,
                format!("{}:{line} not valid UTF-8", ds2.display()),
            );
        }
    };
    let table: toml::Table = match text.parse() {
        Ok(table) => table,
        Err(err) => {
            let err: toml::de::Error = err;
            let line = err.span().map_or(1, |span| line_at(&text, span.start));
            return not_set_up(
                Reason::BrainConfigUnparseable,
                format!("{}:{line} not valid TOML", ds2.display()),
            );
        }
    };
    let Some(path) = table
        .get("database")
        .and_then(toml::Value::as_table)
        .and_then(|database| database.get("path"))
        .and_then(toml::Value::as_str)
    else {
        return not_set_up(Reason::DatabasePathMissing, ds2.display().to_string());
    };
    let database = PathBuf::from(path);
    if !database.is_absolute() {
        return not_set_up(Reason::DatabasePathRelative, path);
    }
    match fs::metadata(&database) {
        Ok(meta) if meta.is_file() => Verdict::SetUp { database },
        Ok(_) => not_set_up(Reason::DatabaseNotAFile, database.display().to_string()),
        Err(err)
            if err.kind() == io::ErrorKind::NotFound
                || err.raw_os_error() == Some(libc::ENOTDIR) =>
        {
            not_set_up(Reason::DatabaseNotFound, database.display().to_string())
        }
        Err(err) => not_set_up(
            Reason::DatabasePathUnreadable,
            format!("{}: {err}", database.display()),
        ),
    }
}

/// The verdict for the process's `HOME`.
pub(crate) fn verdict() -> Verdict {
    verdict_from(std::env::var_os("HOME"))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::{PermissionsExt as _, symlink};
    use std::path::Path;
    use std::process::Command;

    use tempfile::TempDir;

    use super::*;

    /// A `HOME` holding `.config/puck/brain.toml` with `ds2` (or none) and an
    /// existing regular file `db` beside it.
    struct Fx {
        dir: TempDir,
    }

    impl Fx {
        fn new(ds2: Option<&[u8]>) -> Self {
            let dir = TempDir::new().unwrap();
            let cfg = dir.path().join(".config").join("puck");
            fs::create_dir_all(&cfg).unwrap();
            fs::write(dir.path().join("db"), b"").unwrap();
            if let Some(bytes) = ds2 {
                fs::write(cfg.join("brain.toml"), bytes).unwrap();
            }
            Self { dir }
        }

        fn db(&self) -> PathBuf {
            self.dir.path().join("db")
        }

        fn ds2(&self) -> PathBuf {
            self.dir.path().join(".config/puck/brain.toml")
        }

        /// DS-2's bytes and modification time, or `None` when it is absent.
        fn stamp(&self) -> Option<(Vec<u8>, std::time::SystemTime)> {
            let bytes = fs::read(self.ds2()).ok()?;
            let mtime = fs::metadata(self.ds2()).ok()?.modified().ok()?;
            Some((bytes, mtime))
        }

        fn verdict(&self) -> Verdict {
            verdict_from(Some(self.dir.path().as_os_str().to_os_string()))
        }

        fn reason(&self) -> Option<Reason> {
            match self.verdict() {
                Verdict::NotSetUp { reason, .. } => Some(reason),
                Verdict::SetUp { .. } => None,
            }
        }
    }

    fn with_path(path: &Path) -> Vec<u8> {
        format!("[database]\npath = {:?}\n", path.display().to_string()).into_bytes()
    }

    fn is_root() -> bool {
        // SAFETY: geteuid has no preconditions and cannot fail.
        unsafe { libc::geteuid() == 0 }
    }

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

    /// R-9: the closed list is the nine ids the spec names, in its order.
    #[test]
    fn r9_the_reason_ids_are_the_specs_nine() {
        let ids: Vec<_> = Reason::ALL.iter().map(|r| r.id()).collect();
        assert_eq!(
            ids,
            [
                "no-usable-home",
                "brain-config-absent",
                "brain-config-unreadable",
                "brain-config-unparseable",
                "database-path-missing",
                "database-path-relative",
                "database-not-found",
                "database-path-unreadable",
                "database-not-a-file",
            ]
        );
    }

    /// R-9 criterion 1: the live file shape (a `[database]` section, a comment
    /// block, a `[file]` section) naming an existing regular file is set up.
    #[test]
    fn r9_the_live_file_shape_with_an_existing_database_is_set_up() {
        let fx = Fx::new(None);
        let db = fx.db();
        let ds2 = format!(
            "[database]\npath = {:?}\n\n# a comment block\n# brain owns this\n\n[file]\nroot = \"/somewhere/files\"\n",
            db.display().to_string()
        );
        fs::write(fx.ds2(), ds2).unwrap();
        assert_eq!(fx.verdict(), Verdict::SetUp { database: db });
    }

    /// R-9: every key brain owns is tolerated; only `[database].path` is read.
    #[test]
    fn r9_unknown_keys_and_tables_are_tolerated() {
        let fx = Fx::new(None);
        let mut ds2 = String::from("top = 1\n[search]\nx = [1, 2]\n");
        ds2.push_str(&format!(
            "[database]\nextra = true\npath = {:?}\n[file]\nroot = 5\n",
            fx.db().display().to_string()
        ));
        fs::write(fx.ds2(), ds2).unwrap();
        assert_eq!(fx.verdict(), Verdict::SetUp { database: fx.db() });
    }

    /// R-9: the database is checked by `stat`, so a symlink to a regular file
    /// is a regular file there.
    #[test]
    fn r9_a_symlink_to_a_regular_file_is_set_up() {
        let fx = Fx::new(None);
        let link = fx.dir.path().join("link");
        symlink(fx.db(), &link).unwrap();
        fs::write(fx.ds2(), with_path(&link)).unwrap();
        assert_eq!(fx.verdict(), Verdict::SetUp { database: link });
    }

    /// R-9: `HOME` unset, empty or relative is `no-usable-home`, whatever it
    /// holds (a property over generated relative values).
    #[test]
    fn r9_an_unusable_home_is_no_usable_home() {
        let unusable = |home: Option<OsString>| match verdict_from(home) {
            Verdict::NotSetUp { reason, .. } => Some(reason),
            Verdict::SetUp { .. } => None,
        };
        assert_eq!(unusable(None), Some(Reason::NoUsableHome));
        assert_eq!(unusable(Some(OsString::new())), Some(Reason::NoUsableHome));
        let mut rng = Rng(0x2545_F491_4F6C_DD1D);
        for _ in 0..100 {
            let s = non_absolute(&mut rng);
            assert_eq!(
                unusable(Some(OsString::from(&s))),
                Some(Reason::NoUsableHome),
                "{s}"
            );
        }
    }

    /// R-9: each reason id has a fixture that produces it.
    #[test]
    fn r9_each_reason_id_has_a_fixture_producing_it() {
        let mut cases: Vec<(Reason, Fx)> = Vec::new();
        cases.push((Reason::BrainConfigAbsent, Fx::new(None)));
        // Over 64 KiB: a read error on DS-2.
        let big = format!("#{}\n", "a".repeat(65_540));
        cases.push((Reason::BrainConfigUnreadable, Fx::new(Some(big.as_bytes()))));
        cases.push((
            Reason::BrainConfigUnparseable,
            Fx::new(Some(b"[database\n")),
        ));
        cases.push((
            Reason::BrainConfigUnparseable,
            Fx::new(Some(b"# a\n\xff\n")),
        ));
        cases.push((
            Reason::DatabasePathMissing,
            Fx::new(Some(b"[file]\nroot = \"/x\"\n")),
        ));
        cases.push((
            Reason::DatabasePathMissing,
            Fx::new(Some(b"[database]\npath = 5\n")),
        ));
        cases.push((
            Reason::DatabasePathMissing,
            Fx::new(Some(b"database = 5\n")),
        ));
        cases.push((
            Reason::DatabasePathRelative,
            Fx::new(Some(b"[database]\npath = \"a/b/c.db\"\n")),
        ));
        cases.push((
            Reason::DatabasePathRelative,
            Fx::new(Some(b"[database]\npath = \"\"\n")),
        ));
        let notfound = Fx::new(None);
        fs::write(
            notfound.ds2(),
            with_path(&notfound.dir.path().join("missing.db")),
        )
        .unwrap();
        cases.push((Reason::DatabaseNotFound, notfound));
        let enotdir = Fx::new(None);
        fs::write(enotdir.ds2(), with_path(&enotdir.db().join("db"))).unwrap();
        cases.push((Reason::DatabaseNotFound, enotdir));
        let isdir = Fx::new(None);
        fs::write(isdir.ds2(), with_path(isdir.dir.path())).unwrap();
        cases.push((Reason::DatabaseNotAFile, isdir));
        for (want, fx) in cases {
            let before = fx.stamp();
            assert_eq!(fx.reason(), Some(want), "{:?}", fx.verdict());
            assert_eq!(fx.stamp(), before, "DS-2 bytes and mtime unchanged");
        }
    }

    /// R-9 criterion 4 (reader half): a FIFO with no writer at the database
    /// path is `database-not-a-file`, and `stat` does not block on it.
    #[test]
    fn r9_a_fifo_database_is_not_a_file() {
        let fx = Fx::new(None);
        let fifo = fx.dir.path().join("fifo");
        assert!(
            Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success()
        );
        fs::write(fx.ds2(), with_path(&fifo)).unwrap();
        let before = fx.stamp();
        assert_eq!(fx.reason(), Some(Reason::DatabaseNotAFile));
        assert_eq!(fx.stamp(), before, "DS-2 bytes and mtime unchanged");
    }

    /// R-9 criterion 5: a database path under a directory at mode 000 is
    /// `database-path-unreadable`, the detail naming the cause.
    #[test]
    fn r9_a_database_under_a_mode_000_directory_is_unreadable() {
        if is_root() {
            println!("skipped: running as root");
            return;
        }
        let fx = Fx::new(None);
        let locked = fx.dir.path().join("locked");
        fs::create_dir(&locked).unwrap();
        fs::write(locked.join("db"), b"").unwrap();
        fs::write(fx.ds2(), with_path(&locked.join("db"))).unwrap();
        let before = fx.stamp();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let got = fx.verdict();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(fx.stamp(), before, "DS-2 bytes and mtime unchanged");
        match got {
            Verdict::NotSetUp { reason, detail } => {
                assert_eq!(reason, Reason::DatabasePathUnreadable);
                assert!(
                    detail.to_lowercase().contains("permission denied"),
                    "{detail}"
                );
            }
            other @ Verdict::SetUp { .. } => panic!("{other:?}"),
        }
    }

    /// R-9 criterion 6 (reader half): lines 1 to 1000 comments and line 1001 an
    /// unterminated string is `brain-config-unparseable`, the detail carrying
    /// the line number and not the token on that line.
    #[test]
    fn r9_the_unparseable_detail_carries_the_line_number_and_not_the_text() {
        let mut ds2 = "# c\n".repeat(1000);
        ds2.push_str("path = \"zqxj-line-token\n");
        let fx = Fx::new(Some(ds2.as_bytes()));
        match fx.verdict() {
            Verdict::NotSetUp { reason, detail } => {
                assert_eq!(reason, Reason::BrainConfigUnparseable);
                assert!(detail.contains("1001"), "{detail}");
                assert!(!detail.contains("zqxj-line-token"), "{detail}");
            }
            other @ Verdict::SetUp { .. } => panic!("{other:?}"),
        }
    }

    /// R-9: a relative path, as a property: any string not starting with `/` is
    /// `database-path-relative`.
    #[test]
    fn r9_any_non_absolute_path_is_relative() {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        for _ in 0..60 {
            let s = non_absolute(&mut rng);
            let fx = Fx::new(Some(format!("[database]\npath = {s:?}\n").as_bytes()));
            assert_eq!(fx.reason(), Some(Reason::DatabasePathRelative), "{s}");
        }
    }

    /// R-9: the detail is escaped as R16 escapes, so a control byte in a path the
    /// file wrote reaches no terminal.
    #[test]
    fn r9_the_detail_escapes_control_bytes() {
        let fx = Fx::new(Some(b"[database]\npath = \"a\\u001b[2Jb\"\n"));
        match fx.verdict() {
            Verdict::NotSetUp { reason, detail } => {
                assert_eq!(reason, Reason::DatabasePathRelative);
                assert!(detail.contains("\\u{1b}"), "{detail:?}");
                assert!(!detail.chars().any(char::is_control), "{detail:?}");
            }
            other @ Verdict::SetUp { .. } => panic!("{other:?}"),
        }
    }

    /// Warden T3: the unparseable detail is the path, the line and a fixed
    /// phrase, never toml's message, which repeats file text: a duplicate key
    /// prints the key. The sentinel is the key, written twice.
    #[test]
    fn r9_a_duplicate_key_detail_carries_the_line_and_not_the_key() {
        let fx = Fx::new(Some(
            b"# c\n\"zqxj-line-token\" = 1\n\"zqxj-line-token\" = 1\n",
        ));
        match fx.verdict() {
            Verdict::NotSetUp { reason, detail } => {
                assert_eq!(reason, Reason::BrainConfigUnparseable);
                assert_eq!(
                    detail,
                    format!("{}:3 not valid TOML", fx.ds2().display()),
                    "the line is the second occurrence's"
                );
                assert!(!detail.contains("zqxj-line-token"), "{detail}");
            }
            other @ Verdict::SetUp { .. } => panic!("{other:?}"),
        }
    }

    /// An unreadable DS-2's detail is worded as the resolver words a read error:
    /// `reading <path>: <cause>`.
    #[test]
    fn r9_an_unreadable_detail_reads_as_the_resolvers_does() {
        let big = format!("#{}\n", "a".repeat(65_540));
        let fx = Fx::new(Some(big.as_bytes()));
        match fx.verdict() {
            Verdict::NotSetUp { reason, detail } => {
                assert_eq!(reason, Reason::BrainConfigUnreadable);
                assert_eq!(
                    detail,
                    format!("reading {}: larger than 65536 bytes", fx.ds2().display())
                );
            }
            other @ Verdict::SetUp { .. } => panic!("{other:?}"),
        }
    }

    /// `Reason::ALL` is the enum: an exhaustive match with no wildcard gives each
    /// variant an index, so a tenth variant fails to compile here until it is
    /// added, and `ALL` must hold each variant once, in that order.
    #[test]
    fn r9_all_lists_every_variant_once_in_order() {
        fn index(reason: Reason) -> usize {
            match reason {
                Reason::NoUsableHome => 0,
                Reason::BrainConfigAbsent => 1,
                Reason::BrainConfigUnreadable => 2,
                Reason::BrainConfigUnparseable => 3,
                Reason::DatabasePathMissing => 4,
                Reason::DatabasePathRelative => 5,
                Reason::DatabaseNotFound => 6,
                Reason::DatabasePathUnreadable => 7,
                Reason::DatabaseNotAFile => 8,
            }
        }
        let got: Vec<usize> = Reason::ALL.iter().map(|r| index(*r)).collect();
        assert_eq!(got, (0..9).collect::<Vec<_>>());
    }
}
