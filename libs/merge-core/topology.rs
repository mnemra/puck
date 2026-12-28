//! R11–R13, R50–R54 — classify the target repo's topology from its configured
//! remotes, before any other check. Three separately callable steps, composed
//! by the CLI in this order:
//!
//! 1. [`check_environment`] — R11's first step. Reads a list of (name, value)
//!    pairs the caller supplies, never the process, so a test passes a list
//!    and mutates nothing.
//! 2. [`classify`] — R11 (enumeration and reconciliation), R50 (each remote's
//!    URL), R54 (the two role names), R51 (the closed set of shapes, under
//!    those names). A function of config alone: it reads no ref and no
//!    object, so it works over a repository with no commit.
//! 3. [`read_declaration`] — R53. Reads `.puck-merge.toml` from the root tree
//!    of the commit `refs/heads/main` names, and returns R51's result
//!    unchanged beside the declaration state, or refuses.
//!
//! `git2` has no structured URL type, so [`check_url`] hand-parses the three
//! forms R50 (e) permits. Nothing here contacts the network: it reads
//! configured strings and one tree entry.
//!
//! ⛔ **R11, revision 2 — CASE 1 is established POSITIVELY, never inferred
//! from an empty list.** Measured (5035 H2): `Repository::remotes()` does
//! not enumerate a remote that has a `fetch` refspec but no `url` key at
//! all, so such a remote silently classifies as CASE 1; `.flatten().flatten()`
//! over that same enumeration silently drops a non-UTF-8 remote name,
//! defeating a GitHub-remote classification. [`classify`] reconciles
//! `remotes()` against the repository's own `remote.*` config keys
//! (`Config::entries`, which DOES see the orphan) before it reads `[]` as "no
//! remote", and carries every remote name as raw bytes.
//!
//! ⛔ **R50 reads values from config rows, never from `Remote::url()`.** The
//! library returns one `url` and applies the rewrite
//! (`libgit2/src/libgit2/remote.c`, `git_remote_lookup`), so it hides exactly
//! the second value, the `pushurl` and the rewrite R50 refuses. It also
//! rejects a remote name git accepts (`a b`) at `find_remote`, so no remote is
//! looked up by name here.

use std::ffi::{OsStr, OsString};

use crate::error::{MergeError, op_err};
use crate::refs;

/// The entry R53 reads, by this exact name, from `main`'s root tree.
const DECLARATION_FILE: &str = ".puck-merge.toml";

/// R11's seven variables, in the order R11 lists them — the order the
/// refusal names the ones present in.
pub const GIT_ENV_VARS: [&str; 7] = [
    "GIT_CONFIG_GLOBAL",
    "GIT_CONFIG_SYSTEM",
    "GIT_CONFIG_NOSYSTEM",
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_PARAMETERS",
    "GIT_DIR",
    "GIT_COMMON_DIR",
];

/// A remote as every topology message prints it: its name rendered by R11's
/// byte rule ([`render_name`]) and its normalised `owner/repo` (R50).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteRef {
    /// The rendered name. The rendering is injective, so two names compare
    /// equal here exactly when their bytes do.
    pub name: String,
    /// `<owner>/<repo>`, ASCII-lowercased.
    pub owner_repo: String,
}

/// The repository's classified topology (R51). There is no fourth outcome:
/// every other set is an error variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Topology {
    /// CASE 1 — no remote. This repo's own trunk is truth.
    Local,
    /// CASE 2 — exactly one remote, whatever its name. It is both the truth
    /// remote and the push remote. Detected, not landed.
    GitHub(RemoteRef),
    /// CASE 2-fork — exactly the fork-role remote and the canonical-role
    /// remote (R54), naming the same `<repo>` under different owners.
    /// `truth` is the canonical-role remote, `push` the fork-role remote.
    /// Detected, not landed.
    Fork { truth: RemoteRef, push: RemoteRef },
}

/// Where a role name came from (R54). Keyed on the source of the name, not on
/// its value: an explicit setting equal to the default says [`Override`].
///
/// [`Override`]: RoleSource::Override
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleSource {
    /// The variable was absent, so the default applies.
    Default,
    /// The clone's `puck-roles.<variable>` supplied the name.
    Override,
}

impl RoleSource {
    /// The word R12, R51 and R53 print: `default` or `override`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Override => "override",
        }
    }
}

/// One resolved role name (R54). The name has passed the name class
/// (`[A-Za-z0-9._-]+`, beginning alphanumeric), so it is safe to print as is
/// and to pass to git as an argument; it can only be built by [`Roles`]'
/// resolution, never from a string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleName {
    name: String,
    source: RoleSource,
}

impl RoleName {
    /// Parses an override value (R54 (d)): `None` unless it is in the name
    /// class. The only way to build an `Override`.
    pub(crate) fn overriding(value: &[u8]) -> Option<Self> {
        is_role_name(value).then(|| Self {
            // ASCII by the class just checked.
            name: String::from_utf8_lossy(value).into_owned(),
            source: RoleSource::Override,
        })
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn source(&self) -> RoleSource {
        self.source
    }
}

/// R54's result: the fork-role name (the remote work is pushed to) and the
/// canonical-role name (the remote the trunk is mirrored from). The two are
/// never byte-equal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roles {
    fork: RoleName,
    canonical: RoleName,
}

impl Roles {
    /// Default fork-role name — the GitHub standard, `gh repo fork --remote`.
    const DEFAULT_FORK: &'static str = "origin";
    /// Default canonical-role name.
    const DEFAULT_CANONICAL: &'static str = "upstream";

    /// Neither role overridden. Used where a repository has been classified
    /// without a clone's config in play.
    #[must_use]
    pub fn defaults() -> Self {
        Self {
            fork: RoleName {
                name: Self::DEFAULT_FORK.to_string(),
                source: RoleSource::Default,
            },
            canonical: RoleName {
                name: Self::DEFAULT_CANONICAL.to_string(),
                source: RoleSource::Default,
            },
        }
    }

    /// Joins two resolved names, or `None` if they are byte-equal (R54 (e)).
    pub(crate) fn pair(fork: RoleName, canonical: RoleName) -> Option<Self> {
        (fork.name != canonical.name).then_some(Self { fork, canonical })
    }

    #[must_use]
    pub fn fork(&self) -> &RoleName {
        &self.fork
    }

    #[must_use]
    pub fn canonical(&self) -> &RoleName {
        &self.canonical
    }
}

/// [`classify`]'s success value: R51's shape, and the role names it was
/// classified under (R54), which R12, R51 and R53 print.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    pub topology: Topology,
    pub roles: Roles,
}

/// R53's result: whether `main` declares the fork shape. `Declared` is
/// returned only with [`Topology::Fork`]; a declaring CASE 1 or CASE 2 is an
/// error variant (R53 (7), (8)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Declaration {
    None,
    Declared,
}

impl Declaration {
    /// The `<state>` of R12's `declaration:` line.
    #[must_use]
    pub fn as_line_value(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Declared => "fork",
        }
    }
}

/// [`read_declaration`]'s success value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classified {
    pub topology: Topology,
    pub roles: Roles,
    pub declaration: Declaration,
}

/// The two R54 variables, spelt as the section `puck-roles` holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleVariable {
    Fork,
    Canonical,
}

impl RoleVariable {
    /// The full config key, as R54's messages name it.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Fork => "puck-roles.fork",
            Self::Canonical => "puck-roles.canonical",
        }
    }
}

/// R54: why a clone's role override is refused, in the order the checks run.
/// Each variant holds only what its message may print: a key (rendered byte by
/// byte where the clone's writer chose its bytes) and, for the last two, a
/// value that has already passed the name class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RolesFailure {
    /// (a) — an entry at a level other than local.
    Level { key: String, level: &'static str },
    /// (b) — an entry with a subsection, or a variable that is neither
    /// `fork` nor `canonical`.
    Keys { key: String },
    /// (c) — more than one value for one variable.
    Values { variable: RoleVariable },
    /// (d) — a value outside the name class, or no value at all.
    Name { variable: RoleVariable },
    /// (e) — both roles resolve to one name. `variable` is an overriding
    /// variable the remedy can unset: the fork variable when it is set,
    /// otherwise the canonical one (one of the two is always set, because the
    /// defaults differ).
    Roles {
        name: String,
        variable: RoleVariable,
    },
    /// (f) — a variable that is set names no configured remote.
    Missing {
        variable: RoleVariable,
        name: String,
    },
}

impl RolesFailure {
    /// The `failed: <class>` word.
    #[must_use]
    pub fn class(&self) -> &'static str {
        match self {
            Self::Level { .. } => "level",
            Self::Keys { .. } => "keys",
            Self::Values { .. } => "values",
            Self::Name { .. } => "name",
            Self::Roles { .. } => "roles",
            Self::Missing { .. } => "missing",
        }
    }

    /// The key the remedy unsets.
    pub(crate) fn key(&self) -> String {
        match self {
            Self::Level { key, .. } | Self::Keys { key } => key.clone(),
            Self::Values { variable }
            | Self::Name { variable }
            | Self::Roles { variable, .. }
            | Self::Missing { variable, .. } => variable.key().to_string(),
        }
    }

    /// The remedy. A local `--unset-all` cannot clear an entry at another
    /// level, so `level` names only the listing that shows the file the entry
    /// sits in; the other classes name the unset as well.
    pub(crate) fn remedy(&self) -> String {
        const FIND: &str = "`git config --show-origin --get-regexp '^puck-roles\\.'` lists every \
                            entry with the file it sits in";
        match self {
            Self::Level { .. } => format!("remove the entry from the file it sits in: {FIND}"),
            _ => format!(
                "unset it with `git config --local --unset-all {}`; {FIND}",
                self.key()
            ),
        }
    }

    /// What the message says is wrong, naming the level where one is named.
    /// A value is printed only for `roles` and `missing`.
    pub(crate) fn detail(&self) -> String {
        match self {
            Self::Level { key, level } => {
                format!("{key} is set at the {level} level — it is read at the local level only")
            }
            Self::Keys { key } => format!(
                "{key} at the local level is not one of {} or {}",
                RoleVariable::Fork.key(),
                RoleVariable::Canonical.key()
            ),
            Self::Values { variable } => format!(
                "{} at the local level has more than one value",
                variable.key()
            ),
            Self::Name { variable } => format!(
                "{} at the local level has no value, or a value outside the remote-name class",
                variable.key()
            ),
            Self::Roles { name, .. } => format!(
                "{} and {} at the local level resolve to the same name, {name}",
                RoleVariable::Fork.key(),
                RoleVariable::Canonical.key()
            ),
            Self::Missing { variable, name } => format!(
                "{} at the local level names {name}, which is no configured remote",
                variable.key()
            ),
        }
    }
}

/// R53 (4), (6): why a declaration is invalid, named in the order the parse
/// can establish the classes in (R8 reports the first that holds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclarationFailure {
    /// The entry's raw mode is neither `100644` nor `100755`.
    Mode,
    Utf8,
    Toml,
    Keys,
    Landing,
    Canonical,
}

impl DeclarationFailure {
    /// The `failed: <class>` word.
    #[must_use]
    pub fn class(self) -> &'static str {
        match self {
            Self::Mode => "mode",
            Self::Utf8 => "utf-8",
            Self::Toml => "toml",
            Self::Keys => "keys",
            Self::Landing => "landing",
            Self::Canonical => "canonical",
        }
    }
}

/// Which rewrite key matched (R50 (d)), spelt as the message spells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RewriteKey {
    InsteadOf,
    PushInsteadOf,
}

impl RewriteKey {
    fn spelt(self) -> &'static str {
        match self {
            Self::InsteadOf => "insteadOf",
            Self::PushInsteadOf => "pushInsteadOf",
        }
    }
}

/// Which of R50 (b), (d), (e), (g) refused a remote's URL configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnsupportedWhy {
    /// (b) — more than one `url` value, or any `pushurl`.
    SecondUrlOrPushurl,
    /// (d) — a rewrite whose value is a prefix of the URL, at `level`.
    Rewrite {
        key: RewriteKey,
        level: &'static str,
    },
    /// (e) — the URL is none of the three permitted forms.
    Form,
    /// (g) — the path is not `<owner>/<repo>`.
    Path,
}

impl UnsupportedWhy {
    /// The words after `remote '<name>' `. Quotes no URL byte, and never the
    /// permitted forms written as URLs (R50's output rule).
    pub(crate) fn message(&self) -> String {
        match self {
            Self::SecondUrlOrPushurl => "has more than one `url` value, a `pushurl` or a `vcs` \
                key, so the URL git contacts is not the one that was classified — keep one `url` \
                value and no `pushurl` or `vcs`"
                .to_string(),
            Self::Rewrite { key, level } => format!(
                "has its URL rewritten: {} at the {level} level matches it, so the URL git \
                 contacts is not the one that was classified — remove the entry. \
                 `git config --show-origin --get-regexp insteadof` lists both keys with the \
                 file each sits in",
                key.spelt()
            ),
            Self::Form => "has a URL outside the three accepted forms (https, ssh with the git \
                user, or scp-like with the git user, each naming a host and a path) — it may \
                carry a port, another scheme, a local path or a non-ASCII byte"
                .to_string(),
            Self::Path => "has a URL whose path is not owner/repo — one owner segment and one \
                repo segment, in the characters GitHub names allow"
                .to_string(),
        }
    }
}

// ─── R11 step one: the environment ───

/// R11's first step: refuses `git-env-unsupported` when any of
/// [`GIT_ENV_VARS`] is present in `env`, with any value — the empty string
/// included. Presence, not value, is the key: a value-parsing rule would be a
/// second model of git's parsing. The values are never read, because
/// `GIT_CONFIG_PARAMETERS` can carry a credential. The one exception is an
/// empty `XDG_CONFIG_HOME`, which libgit2 and git read differently.
///
/// # Errors
///
/// [`MergeError::GitEnvUnsupported`], naming every variable present in
/// R11's order.
pub fn check_environment(env: &[(OsString, OsString)]) -> Result<(), MergeError> {
    let mut present: Vec<&'static str> = GIT_ENV_VARS
        .iter()
        .copied()
        .filter(|var| {
            env.iter()
                .any(|(name, _)| name.as_os_str() == OsStr::new(var))
        })
        .collect();
    // An EMPTY `XDG_CONFIG_HOME` is read two ways: libgit2 takes it as a
    // cwd-relative `git/config`, git treats it as unset. Only the empty value
    // is refused; a non-empty one is read alike by both.
    if env
        .iter()
        .any(|(name, value)| name.as_os_str() == OsStr::new("XDG_CONFIG_HOME") && value.is_empty())
    {
        present.push("XDG_CONFIG_HOME (empty)");
    }
    if present.is_empty() {
        Ok(())
    } else {
        Err(MergeError::GitEnvUnsupported { present })
    }
}

// ─── R11 rendering ───

/// R11's rendering: a byte in `0x20..=0x7E` other than `\` prints as itself,
/// `\` prints as `\\`, and every other byte prints as `\x` plus two lowercase
/// hex digits. Injective, so distinct names render distinctly, and the result
/// holds no byte outside `0x20..=0x7E`.
#[must_use]
pub fn render_name(name: &[u8]) -> String {
    let mut out = String::with_capacity(name.len());
    for &byte in name {
        match byte {
            b'\\' => out.push_str("\\\\"),
            0x20..=0x7E => out.push(char::from(byte)),
            _ => out.push_str(&format!("\\x{byte:02x}")),
        }
    }
    out
}

// ─── R11 / R50 / R54 / R51: classification ───

/// Classifies `repo`'s topology. Never opens a connection — reads only config.
///
/// In order: every remote name as bytes, reconciled against the
/// repository-local config; every remote in ascending byte order of name
/// through R50, the first failure refusing; then R54's two role names; then
/// R51's closed set, under those names.
///
/// # Errors
///
/// [`MergeError::RemoteUnenumerable`] if `remote.*` config carries a remote
/// the library's own enumeration did not return — checked BEFORE the
/// enumeration's count is ever read as CASE 1. Then R50's refusals
/// (`remote-url-unreadable`, `remote-url-unsupported`, `remote-url-userinfo`,
/// `unsupported-remote-host`), then `remote-roles-invalid`, then
/// `remote-shape-unrecognised`.
pub fn classify(repo: &git2::Repository) -> Result<Classification, MergeError> {
    let raw = repo
        .remotes()
        .map_err(op_err("listing configured remotes"))?;
    // Counted as RAW BYTES, never through `.flatten().flatten()` on the
    // UTF-8-validating `iter()` — that silently dropped a non-UTF-8 name,
    // defeating this exact enumeration (5035 H2's third route).
    let mut names: Vec<Vec<u8>> = raw.iter_bytes().map(<[u8]>::to_vec).collect();

    if let Some(key) = find_unenumerated_remote_key(repo, &names)? {
        return Err(MergeError::RemoteUnenumerable { key });
    }

    // R8: the first failing remote in a stated order is the one reported, so
    // the reported remote does not depend on the library's enumeration order.
    names.sort();
    let rows = read_config_rows(repo)?;
    let rewrites = rewrites_in(&rows);
    let mut remotes = Vec::with_capacity(names.len());
    for name in &names {
        let remote = analyse_remote(name, &rows, &rewrites)?;
        remotes.push((name.clone(), remote));
    }
    // R11's order: R50 for every remote, then R54, then R51.
    let roles = resolve_roles(&rows, &names)?;
    let topology = shape_of(remotes, &roles)?;
    Ok(Classification { topology, roles })
}

/// R51: the set of remotes, each already through R50, as exactly one of the
/// three shapes. `remotes` is in ascending byte order of name. The fork shape
/// needs the fork-role name and the canonical-role name exactly (R54); names
/// are compared as bytes.
fn shape_of(remotes: Vec<(Vec<u8>, RemoteRef)>, roles: &Roles) -> Result<Topology, MergeError> {
    match remotes.as_slice() {
        [] => return Ok(Topology::Local),
        [(_, only)] => return Ok(Topology::GitHub(only.clone())),
        [_, _] => {
            let named = |role: &RoleName| {
                remotes
                    .iter()
                    .find(|(name, _)| name.as_slice() == role.as_str().as_bytes())
                    .map(|(_, remote)| remote)
            };
            // Both roles found among exactly two remotes: R54 (e) made the
            // role names distinct, so these are the two remotes.
            if let (Some(push), Some(truth)) = (named(roles.fork()), named(roles.canonical()))
                && same_repo_other_owner(&truth.owner_repo, &push.owner_repo)
            {
                return Ok(Topology::Fork {
                    truth: truth.clone(),
                    push: push.clone(),
                });
            }
        }
        _ => {}
    }
    Err(MergeError::RemoteShapeUnrecognised {
        remotes: remotes.into_iter().map(|(_, remote)| remote).collect(),
        roles: roles.clone(),
    })
}

/// R51 (c): the same `<repo>`, a different `<owner>`, over normalised forms.
fn same_repo_other_owner(a: &str, b: &str) -> bool {
    match (a.split_once('/'), b.split_once('/')) {
        (Some((owner_a, repo_a)), Some((owner_b, repo_b))) => {
            repo_a == repo_b && owner_a != owner_b
        }
        _ => false,
    }
}

/// One `(key, value, level)` config entry, key and value as raw bytes. `value`
/// is `None` for a bare variable (`fork` alone on a line, which git reads as
/// true): `ConfigEntry::value_bytes` panics on one, so it is never called
/// without `has_value`.
struct ConfigRow {
    key: Vec<u8>,
    value: Option<Vec<u8>>,
    level: git2::ConfigLevel,
}

/// Every entry at every level libgit2 reads for the repository as the tool
/// opens it (R50). Bytes throughout: a non-UTF-8 name or value is data here,
/// not an error.
fn read_config_rows(repo: &git2::Repository) -> Result<Vec<ConfigRow>, MergeError> {
    let config = repo
        .config()
        .map_err(op_err("reading the repository config"))?;
    let mut entries = config
        .entries(None)
        .map_err(op_err("enumerating config entries"))?;
    let mut rows = Vec::new();
    while let Some(entry) = entries.next() {
        let entry = entry.map_err(op_err("reading a config entry"))?;
        rows.push(ConfigRow {
            key: entry.name_bytes().to_vec(),
            value: entry.has_value().then(|| entry.value_bytes().to_vec()),
            level: entry.level(),
        });
    }
    Ok(rows)
}

/// One `url.<base>.insteadOf` or `url.<base>.pushInsteadOf` value.
struct Rewrite<'a> {
    key: RewriteKey,
    level: git2::ConfigLevel,
    value: &'a [u8],
}

fn rewrites_in(rows: &[ConfigRow]) -> Vec<Rewrite<'_>> {
    rows.iter()
        .filter_map(|row| {
            let tail = row.key.strip_prefix(b"url.")?;
            // libgit2 lower-cases a variable name; compare insensitively so
            // the match does not rest on that.
            let lower = tail.to_ascii_lowercase();
            let key = if lower.ends_with(b".pushinsteadof") {
                RewriteKey::PushInsteadOf
            } else if lower.ends_with(b".insteadof") {
                RewriteKey::InsteadOf
            } else {
                return None;
            };
            // A bare rewrite key has no value. git refuses to run on it, so
            // it reads as the empty prefix here: it matches every URL and
            // refuses (d), which is the fail-closed reading.
            Some(Rewrite {
                key,
                level: row.level,
                value: row.value.as_deref().unwrap_or_default(),
            })
        })
        .collect()
}

/// A level's rank for "highest `git2::ConfigLevel` value" (R50), and its
/// lowercased name. `Highest` is a query sentinel, never the level an entry
/// was read at; it ranks above the rest so the match stays total.
fn level_rank(level: git2::ConfigLevel) -> (u8, &'static str) {
    match level {
        git2::ConfigLevel::ProgramData => (1, "programdata"),
        git2::ConfigLevel::System => (2, "system"),
        git2::ConfigLevel::XDG => (3, "xdg"),
        git2::ConfigLevel::Global => (4, "global"),
        git2::ConfigLevel::Local => (5, "local"),
        git2::ConfigLevel::Worktree => (6, "worktree"),
        git2::ConfigLevel::App => (7, "app"),
        git2::ConfigLevel::Highest => (8, "highest"),
    }
}

/// R50 for one remote: `remote.<name>.url` and `.pushurl` rows by exact key
/// bytes, then the seven checks in order.
fn analyse_remote(
    name: &[u8],
    rows: &[ConfigRow],
    rewrites: &[Rewrite<'_>],
) -> Result<RemoteRef, MergeError> {
    let rendered = render_name(name);
    let key = |suffix: &[u8]| {
        let mut k = b"remote.".to_vec();
        k.extend_from_slice(name);
        k.push(b'.');
        k.extend_from_slice(suffix);
        k
    };
    let url_key = key(b"url");
    let pushurl_key = key(b"pushurl");
    let urls: Vec<&ConfigRow> = rows.iter().filter(|r| r.key == url_key).collect();
    // `vcs` makes git hand the remote to a `git-remote-<vcs>` helper, so the
    // URL it contacts is not the one classified: refused beside `pushurl`.
    let vcs_key = key(b"vcs");
    let has_pushurl = rows
        .iter()
        .any(|r| r.key == pushurl_key || r.key == vcs_key);

    // (a)
    let unreadable = || MergeError::RemoteUrlUnreadable {
        name: rendered.clone(),
    };
    let Some(first) = urls.first() else {
        return Err(unreadable());
    };
    // A bare `url` line has no value: unreadable, like the empty string.
    let single = first.value.as_deref().filter(|value| !value.is_empty());
    if urls.len() == 1 && single.is_none() {
        return Err(unreadable());
    }
    // (b)
    if urls.len() > 1 || has_pushurl {
        return Err(MergeError::RemoteUrlUnsupported {
            name: rendered,
            why: UnsupportedWhy::SecondUrlOrPushurl,
        });
    }
    let Some(value) = single else {
        return Err(unreadable());
    };
    // (c)–(g)
    match check_url(value, rewrites) {
        Ok(owner_repo) => Ok(RemoteRef {
            name: rendered,
            owner_repo,
        }),
        Err(UrlRefusal::Userinfo) => Err(MergeError::RemoteUrlUserinfo { name: rendered }),
        Err(UrlRefusal::Rewrite { key, level }) => Err(MergeError::RemoteUrlUnsupported {
            name: rendered,
            why: UnsupportedWhy::Rewrite { key, level },
        }),
        Err(UrlRefusal::Form) => Err(MergeError::RemoteUrlUnsupported {
            name: rendered,
            why: UnsupportedWhy::Form,
        }),
        Err(UrlRefusal::Host(host)) => Err(MergeError::UnsupportedRemoteHost {
            name: rendered,
            host,
        }),
        Err(UrlRefusal::Path) => Err(MergeError::RemoteUrlUnsupported {
            name: rendered,
            why: UnsupportedWhy::Path,
        }),
    }
}

/// Which of R50 (c)–(g) refused a URL value.
#[derive(Debug, PartialEq, Eq)]
enum UrlRefusal {
    /// (c)
    Userinfo,
    /// (d)
    Rewrite {
        key: RewriteKey,
        level: &'static str,
    },
    /// (e)
    Form,
    /// (f) — the host, which is the one URL byte a message may print.
    Host(String),
    /// (g)
    Path,
}

/// R50 (c)–(g) over one configured `url` value, in order, returning the
/// normalised `owner/repo`. (a) and (b) are about the config rows, not the
/// value, and run in [`analyse_remote`].
fn check_url(url: &[u8], rewrites: &[Rewrite<'_>]) -> Result<String, UrlRefusal> {
    // (c) `@` anywhere except in a leading `git@` or `ssh://git@`.
    let after_user = url
        .strip_prefix(b"ssh://git@")
        .or_else(|| url.strip_prefix(b"git@"))
        .unwrap_or(url);
    if after_user.contains(&b'@') {
        return Err(UrlRefusal::Userinfo);
    }
    // (d) a rewrite whose value is a byte prefix of the URL. The message
    // names one: the highest level, `insteadOf` before `pushInsteadOf`.
    let matching = rewrites
        .iter()
        .filter(|r| url.starts_with(r.value))
        .max_by_key(|r| (level_rank(r.level).0, r.key == RewriteKey::InsteadOf));
    if let Some(rewrite) = matching {
        return Err(UrlRefusal::Rewrite {
            key: rewrite.key,
            level: level_rank(rewrite.level).1,
        });
    }
    // (e)
    let (host, path) = split_url(url).ok_or(UrlRefusal::Form)?;
    // (f) `host` is `[A-Za-z0-9.-]+` by (e), so it is ASCII.
    if !host.eq_ignore_ascii_case(b"github.com") {
        return Err(UrlRefusal::Host(String::from_utf8_lossy(host).into_owned()));
    }
    // (g)
    normalise_path(path).ok_or(UrlRefusal::Path)
}

/// R50 (e): `https://<host>/<path>`, `ssh://git@<host>/<path>` or
/// `git@<host>:<path>`, the scheme in lowercase, `<host>` one or more bytes
/// of `[A-Za-z0-9.-]`. Returns `(host, path)`.
fn split_url(url: &[u8]) -> Option<(&[u8], &[u8])> {
    // Any non-ASCII byte, anywhere in the URL, fails (e).
    if !url.is_ascii() {
        return None;
    }
    let (rest, separator) = if let Some(rest) = url.strip_prefix(b"https://") {
        (rest, b'/')
    } else if let Some(rest) = url.strip_prefix(b"ssh://git@") {
        (rest, b'/')
    } else if let Some(rest) = url.strip_prefix(b"git@") {
        (rest, b':')
    } else {
        return None;
    };
    let at = rest.iter().position(|&b| b == separator)?;
    let (host, path) = (rest.get(..at)?, rest.get(at + 1..)?);
    let host_ok = !host.is_empty()
        && host
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    host_ok.then_some((host, path))
}

/// R50 (g): remove one trailing `/` if present, then one trailing `.git` if
/// present; what is left must be `<owner>/<repo>`. Returns it lowercased.
fn normalise_path(path: &[u8]) -> Option<String> {
    let path = path.strip_suffix(b"/").unwrap_or(path);
    let path = path.strip_suffix(b".git").unwrap_or(path);
    let slash = path.iter().position(|&b| b == b'/')?;
    let (owner, repo) = (path.get(..slash)?, path.get(slash + 1..)?);
    if !is_owner(owner) || !is_repo(repo) {
        return None;
    }
    // Both halves are ASCII by the byte classes just checked.
    Some(String::from_utf8_lossy(path).to_ascii_lowercase())
}

/// `<owner>`: one or more bytes of `[A-Za-z0-9_-]` (R50 (g), R53 (6)).
fn is_owner(owner: &[u8]) -> bool {
    !owner.is_empty()
        && owner
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// `<repo>`: one or more bytes of `[A-Za-z0-9._-]` that is neither `.` nor
/// `..` (R50 (g), R53 (6)).
fn is_repo(repo: &[u8]) -> bool {
    !repo.is_empty()
        && repo != b"."
        && repo != b".."
        && repo
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
}

/// The repository-LOCAL config level only (`.git/config`), never the
/// merged view `Repository::config()` returns.
///
/// ⛔ **5039 LOW** — `repo.config()` merges local, global, system and
/// worktree levels; reconciling against that merged view means an
/// operator's inherited GLOBAL `remote.*` key (e.g. a personal
/// `remote.pushDefault` habit) could make an ordinary, fully-enumerated LOCAL
/// remote refuse `remote-unenumerable` for a key that names no local remote
/// at all. R11's reconciliation asks what THIS repository's `.git/` says
/// versus what `remotes()` enumerated from it; R50 asks what git will
/// contact, and reads every level (V-Consistency's one-sentence reason).
fn local_config(repo: &git2::Repository) -> Result<git2::Config, MergeError> {
    repo.config()
        .and_then(|c| c.open_level(git2::ConfigLevel::Local))
        .map_err(op_err("reading the repository-local config"))
}

/// A `remote.<name>.<key>` config entry whose `<name>` is not among
/// `enumerated` (raw bytes) — `Repository::remotes()` silently drops a
/// remote with a `fetch` refspec but no `url` key (measured), while
/// `Config::entries` sees it. Returns the offending config key, for the
/// refusal message; `Ok(None)` means every `remote.*` key's name IS in the
/// enumeration.
///
/// ⛔ **5039 M2 — operates on RAW BYTES throughout, never `ConfigEntry::name()`.**
/// A key that did not decode used to be skipped, so a non-UTF-8 remote name
/// with no `url` key fell through this reconciliation — "inability to
/// evaluate silently skipped", which `control-integrity` forbids. The
/// `continue`s that remain are for a key shape this glob was never meant to
/// reconcile (no `remote.` prefix, or no interior `.` — e.g.
/// `remote.pushDefault`), not for an encoding failure.
fn find_unenumerated_remote_key(
    repo: &git2::Repository,
    enumerated: &[Vec<u8>],
) -> Result<Option<String>, MergeError> {
    let config = local_config(repo)?;
    let mut entries = config
        .entries(Some("remote\\..*"))
        .map_err(op_err("enumerating remote.* config keys"))?;
    while let Some(entry) = entries.next() {
        let entry = entry.map_err(op_err("reading a remote.* config entry"))?;
        let key = entry.name_bytes();
        let Some(rest) = key.strip_prefix(b"remote.") else {
            continue;
        };
        // `remote.<name>.<key>` — a name containing its own dots defeats
        // this split; git remote names in practice do not.
        let Some(dot) = rest.iter().rposition(|&b| b == b'.') else {
            continue;
        };
        let Some(remote_name) = rest.get(..dot) else {
            continue;
        };
        if !enumerated.iter().any(|n| n.as_slice() == remote_name) {
            // Rendered byte by byte (R11): the key holds the remote's name,
            // which the clone's writer chose.
            return Ok(Some(render_name(key)));
        }
    }
    Ok(None)
}

// ─── R54: the role names ───

/// The section R54 reads, with its trailing dot, as a key prefix.
const ROLES_SECTION: &[u8] = b"puck-roles.";

/// R54's name class: one or more bytes of `[A-Za-z0-9._-]` beginning with a
/// byte of `[A-Za-z0-9]`. It begins alphanumeric because R52's procedures pass
/// a role name to `git` as an argument, and a leading `-` would be an option.
fn is_role_name(value: &[u8]) -> bool {
    value.first().is_some_and(u8::is_ascii_alphanumeric)
        && value
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
}

/// R54: resolves the fork-role and canonical-role names from the
/// `puck-roles` section of the repository's config, or refuses
/// `remote-roles-invalid`. `remote_names` is the enumeration R11 reconciled.
///
/// Every entry of the section is inspected at every level libgit2 reads, so
/// an entry that cannot apply is refused rather than skipped: an ignored entry
/// would fall back to the defaults, and the defaults can assign the roles the
/// other way round from what the operator set. The classes run in R54's order
/// and the first that holds is the one reported; within a class the entry
/// reported is the first in the library's iteration order.
fn resolve_roles(rows: &[ConfigRow], remote_names: &[Vec<u8>]) -> Result<Roles, MergeError> {
    let refuse = |failed| Err(MergeError::RemoteRolesInvalid { failed });

    // Section names compare case-insensitively, as git compares them.
    let entries: Vec<(&ConfigRow, &[u8])> = rows
        .iter()
        .filter_map(|row| {
            let (head, rest) = row.key.split_at_checked(ROLES_SECTION.len())?;
            head.eq_ignore_ascii_case(ROLES_SECTION)
                .then_some((row, rest))
        })
        .collect();

    // (a) level
    if let Some((row, _)) = entries
        .iter()
        .find(|(row, _)| row.level != git2::ConfigLevel::Local)
    {
        return refuse(RolesFailure::Level {
            key: render_name(&row.key),
            level: level_rank(row.level).1,
        });
    }

    // (b) keys. The variable is the whole of what follows the section: any
    // dot in it opens a subsection, which git compares case-sensitively and
    // R54 refuses outright.
    let mut set: Vec<(RoleVariable, &ConfigRow)> = Vec::with_capacity(entries.len());
    for (row, rest) in &entries {
        let variable = if rest.eq_ignore_ascii_case(b"fork") {
            RoleVariable::Fork
        } else if rest.eq_ignore_ascii_case(b"canonical") {
            RoleVariable::Canonical
        } else {
            return refuse(RolesFailure::Keys {
                key: render_name(&row.key),
            });
        };
        set.push((variable, row));
    }
    let of = |variable: RoleVariable| -> Vec<&ConfigRow> {
        set.iter()
            .filter(|(v, _)| *v == variable)
            .map(|(_, row)| *row)
            .collect()
    };
    let both = [RoleVariable::Fork, RoleVariable::Canonical];

    // (c) values
    for variable in both {
        if of(variable).len() > 1 {
            return refuse(RolesFailure::Values { variable });
        }
    }

    // (d) name. A bare variable has no value and reads as true to git. The
    // name is parsed once, here, into a `RoleName` that cannot be invalid.
    let mut chosen: [Option<RoleName>; 2] = [None, None];
    for (slot, variable) in chosen.iter_mut().zip(both) {
        if let Some(row) = of(variable).first() {
            match row.value.as_deref().and_then(RoleName::overriding) {
                Some(name) => *slot = Some(name),
                None => return refuse(RolesFailure::Name { variable }),
            }
        }
    }

    // Defaults apply to an absent variable; a present one is an override.
    let [fork_set, canonical_set] = chosen;
    let defaults = Roles::defaults();
    let fork = fork_set.clone().unwrap_or(defaults.fork);
    let canonical = canonical_set.clone().unwrap_or(defaults.canonical);

    // (e) roles, in every shape: one name for both roles would make the push
    // target the canonical remote.
    let Some(roles) = Roles::pair(fork.clone(), canonical) else {
        let variable = if fork_set.is_some() {
            RoleVariable::Fork
        } else {
            RoleVariable::Canonical
        };
        return refuse(RolesFailure::Roles {
            name: fork.name,
            variable,
        });
    };

    // (f) missing. A default is never checked, so a clone with one remote
    // `origin` and no override is not refused.
    for (variable, set_name) in both.into_iter().zip([fork_set, canonical_set]) {
        if let Some(role) = set_name
            && !remote_names
                .iter()
                .any(|n| n.as_slice() == role.name.as_bytes())
        {
            return refuse(RolesFailure::Missing {
                variable,
                name: role.name,
            });
        }
    }
    Ok(roles)
}

// ─── R53: the declaration ───

/// R53: whether the repository declares the fork shape, from exactly one
/// source — the entry `.puck-merge.toml` in the root tree of the commit
/// `refs/heads/main` names. No working tree, index, other ref or config key.
///
/// Runs after R51 returned any of its three shapes. Returns `topology`
/// unchanged beside the declaration state, or refuses, at the first of
/// steps (1)–(8) that does.
///
/// # Errors
///
/// [`MergeError::TrunkMissing`] (carrying the `truth:` line where a remote
/// exists); [`MergeError::OperationalFailure`] naming `.puck-merge.toml` on a
/// commit, tree or blob read failure; [`MergeError::MergeDeclarationInvalid`];
/// [`MergeError::RemoteNotCanonical`]; [`MergeError::RemoteForkRequired`].
pub fn read_declaration(
    repo: &git2::Repository,
    classification: Classification,
) -> Result<Classified, MergeError> {
    let Classification { topology, roles } = classification;
    // (1) R14's resolution. A missing `main` in a repository with a remote
    // carries R12's `truth:` line, so the skill's route can check git's
    // resolved URL before it contacts that remote.
    let trunk = refs::resolve_trunk(repo).map_err(|err| match err {
        MergeError::TrunkMissing { repo, .. } => MergeError::TrunkMissing {
            repo,
            truth: truth_of(&topology),
        },
        other => other,
    })?;
    // (2)
    let commit = repo.find_commit(trunk.target()).map_err(op_err(format!(
        "reading the commit main points at, to read {DECLARATION_FILE}"
    )))?;
    let tree = commit.tree().map_err(op_err(format!(
        "reading main's root tree, to read {DECLARATION_FILE}"
    )))?;
    // (3) A repository that does not declare: R51's result stands.
    let Some(entry) = tree.get_name(DECLARATION_FILE) else {
        return Ok(Classified {
            topology,
            roles,
            declaration: Declaration::None,
        });
    };
    // (4) The raw mode, as the tree object stores it — never the normalised
    // `filemode`, which maps a stored `100664` to `100644`.
    if entry.filemode_raw() != 0o100_644 && entry.filemode_raw() != 0o100_755 {
        return Err(invalid(DeclarationFailure::Mode));
    }
    // (5)
    let blob = repo.find_blob(entry.id()).map_err(op_err(format!(
        "reading the blob of {DECLARATION_FILE} on main"
    )))?;
    // (6)
    let canonical = parse_declaration(blob.content()).map_err(invalid)?;
    // (7) The comparison is keyed on the remote named the canonical-role
    // name, which is the truth remote by name (R51 (c)).
    if let Some(remote) = canonical_role_remote(&topology, &roles)
        && remote.owner_repo != canonical
    {
        return Err(MergeError::RemoteNotCanonical {
            remote: remote.clone(),
            role_source: roles.canonical().source(),
            canonical,
        });
    }
    // (8)
    match topology {
        Topology::Local => Err(MergeError::RemoteForkRequired {
            remotes: Vec::new(),
            roles,
        }),
        Topology::GitHub(only) => Err(MergeError::RemoteForkRequired {
            remotes: vec![only],
            roles,
        }),
        // (9)
        Topology::Fork { .. } => Ok(Classified {
            topology,
            roles,
            declaration: Declaration::Declared,
        }),
    }
}

fn invalid(failed: DeclarationFailure) -> MergeError {
    MergeError::MergeDeclarationInvalid { failed }
}

/// The remote R12's `truth:` line names, where there is one.
fn truth_of(topology: &Topology) -> Option<RemoteRef> {
    match topology {
        Topology::Local => None,
        Topology::GitHub(only) => Some(only.clone()),
        Topology::Fork { truth, .. } => Some(truth.clone()),
    }
}

/// The remote named exactly the canonical-role name (R54), if any. In CASE 2
/// that is the one remote only when it carries that name; in the fork shape it
/// is the truth remote, which R51 (c) assigned by that name. A role name is
/// printable ASCII outside `\`, so the rendered name equals the bytes.
fn canonical_role_remote<'a>(topology: &'a Topology, roles: &Roles) -> Option<&'a RemoteRef> {
    match topology {
        Topology::Local => None,
        Topology::GitHub(only) => (only.name == roles.canonical().as_str()).then_some(only),
        Topology::Fork { truth, .. } => Some(truth),
    }
}

/// R53 (6): the blob is accepted only if it is valid UTF-8 and a TOML
/// document whose root table holds exactly `landing` and `canonical`, with
/// `landing = "fork"` and `canonical` an `<owner>/<repo>` string. Returns
/// `canonical` lowercased. The class refused is the first that holds, in the
/// order the parse can establish them.
fn parse_declaration(bytes: &[u8]) -> Result<String, DeclarationFailure> {
    let text = std::str::from_utf8(bytes).map_err(|_not_utf8| DeclarationFailure::Utf8)?;
    let table: toml::Table = text.parse().map_err(|_not_toml| DeclarationFailure::Toml)?;
    let (Some(landing), Some(canonical), 2) =
        (table.get("landing"), table.get("canonical"), table.len())
    else {
        return Err(DeclarationFailure::Keys);
    };
    if landing.as_str() != Some("fork") {
        return Err(DeclarationFailure::Landing);
    }
    let canonical = canonical
        .as_str()
        .filter(|value| is_owner_slash_repo(value.as_bytes()))
        .ok_or(DeclarationFailure::Canonical)?;
    Ok(canonical.to_ascii_lowercase())
}

/// `<owner>/<repo>` and nothing else — nothing is stripped, so a trailing
/// `/` or `.git` is part of the value and `.git` is part of `<repo>`.
fn is_owner_slash_repo(value: &[u8]) -> bool {
    value
        .iter()
        .position(|&b| b == b'/')
        .and_then(|slash| Some((value.get(..slash)?, value.get(slash + 1..)?)))
        .is_some_and(|(owner, repo)| is_owner(owner) && is_repo(repo))
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use tempfile::TempDir;

    use super::*;

    fn git_fixture(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .status()
            .unwrap();
        assert!(status.success(), "fixture command failed: git {args:?}");
    }

    fn init_repo() -> TempDir {
        let dir = TempDir::new().unwrap();
        git_fixture(dir.path(), &["init", "-q", "-b", "main"]);
        dir
    }

    /// A repository with one commit on `main` carrying `files` (name, bytes).
    fn repo_with_main(files: &[(&str, &[u8])]) -> TempDir {
        let dir = init_repo();
        for (name, bytes) in files {
            std::fs::write(dir.path().join(name), bytes).unwrap();
            git_fixture(dir.path(), &["add", name]);
        }
        git_fixture(
            dir.path(),
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.invalid",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "base #1",
            ],
        );
        dir
    }

    fn remote_ref(name: &str, owner_repo: &str) -> RemoteRef {
        RemoteRef {
            name: name.to_string(),
            owner_repo: owner_repo.to_string(),
        }
    }

    // ─── R50: the URL grammar and its normalisation (the spec's unit test) ───

    /// R50's first criterion: every accepted URL normalises to `acme/widget`.
    #[test]
    fn every_accepted_url_normalises_to_the_same_repository() {
        for url in [
            "https://github.com/acme/widget.git",
            "https://github.com/acme/widget",
            "https://github.com/acme/widget/",
            "https://github.com/acme/widget.git/",
            "ssh://git@github.com/acme/widget.git",
            "git@github.com:acme/widget.git",
            "git@GitHub.COM:Acme/Widget.git",
        ] {
            assert_eq!(
                check_url(url.as_bytes(), &[]),
                Ok("acme/widget".to_string()),
                "{url}"
            );
        }
    }

    /// Only one trailing `.git` is removed.
    #[test]
    fn only_one_trailing_dot_git_is_removed() {
        assert_eq!(
            check_url(b"https://github.com/acme/widget.git.git", &[]),
            Ok("acme/widget.git".to_string())
        );
    }

    /// R50's refused URLs, each to its step. (a), (b) and (d) are about the
    /// config rows rather than the value; (d) is exercised below.
    #[test]
    fn every_refused_url_maps_to_its_step() {
        for url in [
            "https://u:SECRETTOKEN@github.com/acme/widget.git",
            "https://SECRETTOKEN@github.com/acme/widget.git",
            "ssh://git:SECRETTOKEN@github.com/acme/widget.git",
            "ssh://SECRETTOKEN@github.com/acme/widget.git",
            "SECRETTOKEN@github.com:acme/widget.git",
            "https://github.com@SECRETTOKEN.example/acme/widget.git",
        ] {
            assert_eq!(
                check_url(url.as_bytes(), &[]),
                Err(UrlRefusal::Userinfo),
                "(c) {url}"
            );
        }
        for url in [
            "http://github.com/acme/widget.git",
            "HTTPS://github.com/acme/widget.git",
            "https://github.com:443/acme/widget.git",
            "ssh://git@github.com:22/acme/widget.git",
            "ssh://github.com/acme/widget.git",
            "https://github.com",
            "/srv/git/widget.git",
            "file:///srv/git/widget.git",
        ] {
            assert_eq!(
                check_url(url.as_bytes(), &[]),
                Err(UrlRefusal::Form),
                "(e) {url}"
            );
        }
        // (e): any non-ASCII byte, anywhere in the URL, fails here — not at (g).
        assert_eq!(
            check_url(b"https://github.com/acme/wid\xffget.git", &[]),
            Err(UrlRefusal::Form),
            "(e) non-ASCII byte in the path"
        );
        assert_eq!(
            check_url(b"https://git\xffhub.com/acme/widget.git", &[]),
            Err(UrlRefusal::Form),
            "(e) non-ASCII byte in the host"
        );
        assert_eq!(
            check_url(b"https://github.com.evil.example/acme/widget.git", &[]),
            Err(UrlRefusal::Host("github.com.evil.example".to_string()))
        );
        for url in [
            &b"git@github.com:/acme/widget.git"[..],
            b"https://github.com/acme/widget/extra",
            b"https://github.com//widget.git",
            b"https://github.com/acme/..",
            b"https://github.com/acme/widget.git?t=SECRETTOKEN",
            b"https://github.com/acme/wid%67et.git",
        ] {
            assert_eq!(
                check_url(url, &[]),
                Err(UrlRefusal::Path),
                "(g) {}",
                String::from_utf8_lossy(url)
            );
        }
    }

    /// R50 (d): an empty value is a prefix of every URL, and the highest
    /// level wins, `insteadOf` before `pushInsteadOf` at one level.
    #[test]
    fn rewrite_refusal_names_the_highest_level_then_insteadof() {
        let url = b"https://github.com/acme/widget.git";
        let rewrite = |key, level, value: &'static [u8]| Rewrite { key, level, value };
        assert_eq!(
            check_url(
                url,
                &[rewrite(
                    RewriteKey::InsteadOf,
                    git2::ConfigLevel::Local,
                    b""
                )]
            ),
            Err(UrlRefusal::Rewrite {
                key: RewriteKey::InsteadOf,
                level: "local"
            })
        );
        assert_eq!(
            check_url(
                url,
                &[
                    rewrite(
                        RewriteKey::InsteadOf,
                        git2::ConfigLevel::Global,
                        b"https://github.com/acme/"
                    ),
                    rewrite(
                        RewriteKey::PushInsteadOf,
                        git2::ConfigLevel::Local,
                        b"https://github.com/acme/"
                    ),
                    rewrite(
                        RewriteKey::PushInsteadOf,
                        git2::ConfigLevel::Local,
                        b"https://nowhere.example/"
                    ),
                ]
            ),
            Err(UrlRefusal::Rewrite {
                key: RewriteKey::PushInsteadOf,
                level: "local"
            })
        );
        assert_eq!(
            check_url(
                url,
                &[
                    rewrite(
                        RewriteKey::PushInsteadOf,
                        git2::ConfigLevel::Local,
                        b"https://github.com/acme/"
                    ),
                    rewrite(
                        RewriteKey::InsteadOf,
                        git2::ConfigLevel::Local,
                        b"https://github.com/"
                    ),
                ]
            ),
            Err(UrlRefusal::Rewrite {
                key: RewriteKey::InsteadOf,
                level: "local"
            })
        );
        // Not a prefix: no refusal.
        assert_eq!(
            check_url(
                url,
                &[rewrite(
                    RewriteKey::InsteadOf,
                    git2::ConfigLevel::Local,
                    b"https://gitlab.example.org/"
                )]
            ),
            Ok("acme/widget".to_string())
        );
    }

    // ─── R11: the rendering and the environment ───

    #[test]
    fn rendering_is_injective_over_the_bytes_r11_names() {
        assert_eq!(render_name(b"origin"), "origin");
        assert_eq!(render_name(b"a b"), "a b");
        assert_eq!(render_name(b"a\\b"), "a\\\\b");
        assert_eq!(render_name(b"a\tc"), "a\\x09c");
        assert_ne!(render_name(b"\xff"), render_name(b"\xfe"));
        assert_eq!(render_name(b"\xff"), "\\xff");
        // A literal backslash-x sequence must not collide with a real byte.
        assert_ne!(render_name(b"\\xff"), render_name(b"\xff"));
    }

    fn env_of(names: &[&str]) -> Vec<(OsString, OsString)> {
        names
            .iter()
            .map(|n| (OsString::from(n), OsString::from("v")))
            .collect()
    }

    /// R11: presence, not value; every variable named, in R11's order; and a
    /// variable outside the seven is no refusal.
    #[test]
    fn environment_check_names_every_present_variable_in_the_specs_order() {
        check_environment(&[]).unwrap();
        check_environment(&env_of(&["GIT_CONFIG_KEY_0", "GIT_CONFIG", "HOME"])).unwrap();
        for var in GIT_ENV_VARS {
            let err = check_environment(&env_of(&[var])).unwrap_err();
            assert!(
                matches!(&err, MergeError::GitEnvUnsupported { present } if present == &[var]),
                "{err:?}"
            );
        }
        // Supplied out of order, an empty value included.
        let env = vec![
            (OsString::from("GIT_DIR"), OsString::new()),
            (OsString::from("GIT_CONFIG_SYSTEM"), OsString::from("0")),
        ];
        let err = check_environment(&env).unwrap_err();
        assert!(
            matches!(&err, MergeError::GitEnvUnsupported { present }
                if present == &["GIT_CONFIG_SYSTEM", "GIT_DIR"]),
            "{err:?}"
        );
        assert!(err.stderr_line().contains("unset for the whole procedure"));
    }

    // ─── classify(), via a real repo ───

    #[test]
    fn no_remote_is_local() {
        let dir = init_repo();
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert_eq!(classify(&repo).unwrap().topology, Topology::Local);
    }

    #[test]
    fn single_github_remote_is_case_2_whatever_its_name() {
        let dir = init_repo();
        git_fixture(
            dir.path(),
            &[
                "remote",
                "add",
                "upstream",
                "git@github.com:peter/example.git",
            ],
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert_eq!(
            classify(&repo).unwrap().topology,
            Topology::GitHub(remote_ref("upstream", "peter/example"))
        );
    }

    #[test]
    fn non_github_host_is_refused() {
        let dir = init_repo();
        git_fixture(
            dir.path(),
            &[
                "remote",
                "add",
                "origin",
                "https://gitlab.com/peter/example.git",
            ],
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = classify(&repo).unwrap_err();
        assert!(
            matches!(err, MergeError::UnsupportedRemoteHost { ref host, .. } if host == "gitlab.com"),
            "{err:?}"
        );
    }

    fn add_remote(dir: &Path, name: &str, url: &str) {
        git_fixture(dir, &["remote", "add", name, url]);
    }

    /// R51 (c) under R54's defaults: `upstream` is the canonical-role remote
    /// (truth), `origin` the fork-role remote (push); one repo name, two
    /// owners. Both roles are marked as defaults.
    #[test]
    fn origin_plus_upstream_is_the_fork_shape_by_default() {
        let dir = init_repo();
        add_remote(dir.path(), "upstream", "git@github.com:acme/widget.git");
        add_remote(dir.path(), "origin", "https://github.com/Peter/Widget");
        let repo = git2::Repository::open(dir.path()).unwrap();
        let classification = classify(&repo).unwrap();
        assert_eq!(
            classification.topology,
            Topology::Fork {
                truth: remote_ref("upstream", "acme/widget"),
                push: remote_ref("origin", "peter/widget"),
            }
        );
        assert_eq!(classification.roles, Roles::defaults());
        assert_eq!(classification.roles.fork().source(), RoleSource::Default);
    }

    /// R54: an override assigns the roles; the 2026-09-15 names are one. The
    /// source marker is keyed on where the name came from, so an explicit
    /// setting equal to the default says `Override`.
    #[test]
    fn an_override_assigns_the_roles_and_an_explicit_default_is_still_an_override() {
        let dir = init_repo();
        add_remote(dir.path(), "origin", "git@github.com:acme/widget.git");
        add_remote(dir.path(), "fork", "git@github.com:peter/widget.git");
        git_fixture(
            dir.path(),
            &["config", "--local", "puck-roles.fork", "fork"],
        );
        git_fixture(
            dir.path(),
            &["config", "--local", "puck-roles.canonical", "origin"],
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        let classification = classify(&repo).unwrap();
        assert_eq!(
            classification.topology,
            Topology::Fork {
                truth: remote_ref("origin", "acme/widget"),
                push: remote_ref("fork", "peter/widget"),
            }
        );
        assert_eq!(classification.roles.fork().source(), RoleSource::Override);
        assert_eq!(
            classification.roles.canonical().source(),
            RoleSource::Override
        );

        // Explicit settings equal to the defaults, over the default layout.
        let dir = init_repo();
        add_remote(dir.path(), "upstream", "git@github.com:acme/widget.git");
        add_remote(dir.path(), "origin", "git@github.com:peter/widget.git");
        git_fixture(
            dir.path(),
            &["config", "--local", "PUCK-ROLES.fork", "origin"],
        );
        git_fixture(
            dir.path(),
            &["config", "--local", "puck-roles.canonical", "upstream"],
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        let classification = classify(&repo).unwrap();
        assert_eq!(classification.roles.fork().as_str(), "origin");
        assert_eq!(classification.roles.fork().source(), RoleSource::Override);
        assert_eq!(
            classification.roles.canonical().source(),
            RoleSource::Override
        );
    }

    /// R51: every set outside the closed set, with every remote named.
    #[test]
    fn sets_outside_the_closed_set_are_shape_unrecognised() {
        let cases: &[&[(&str, &str)]] = &[
            // different repo names
            &[
                ("upstream", "git@github.com:acme/widget.git"),
                ("origin", "git@github.com:peter/gadget.git"),
            ],
            // one repository over two transports
            &[
                ("origin", "https://github.com/acme/widget.git"),
                ("ssh_origin", "git@github.com:acme/widget.git"),
            ],
            // the role names, one repository
            &[
                ("upstream", "git@github.com:acme/widget.git"),
                ("origin", "https://github.com/acme/widget.git"),
            ],
            // the names are compared as bytes
            &[
                ("Upstream", "git@github.com:acme/widget.git"),
                ("origin", "git@github.com:peter/widget.git"),
            ],
            &[
                ("upstream", "git@github.com:acme/widget.git"),
                ("origins", "git@github.com:peter/widget.git"),
            ],
            // the 2026-09-15 names, with no override
            &[
                ("origin", "git@github.com:acme/widget.git"),
                ("fork", "git@github.com:peter/widget.git"),
            ],
            // three remotes
            &[
                ("upstream", "git@github.com:acme/widget.git"),
                ("origin", "git@github.com:peter/widget.git"),
                ("ssh_upstream", "git@github.com:acme/widget.git"),
            ],
        ];
        for case in cases {
            let dir = init_repo();
            for (name, url) in *case {
                add_remote(dir.path(), name, url);
            }
            let repo = git2::Repository::open(dir.path()).unwrap();
            let err = classify(&repo).unwrap_err();
            let MergeError::RemoteShapeUnrecognised { remotes, roles } = &err else {
                panic!("{case:?}: {err:?}");
            };
            assert_eq!(roles, &Roles::defaults(), "{case:?}");
            let mut named: Vec<&str> = remotes.iter().map(|r| r.name.as_str()).collect();
            let mut expected: Vec<&str> = case.iter().map(|(n, _)| *n).collect();
            expected.sort_unstable();
            // Ascending byte order, as R51 prints them.
            assert_eq!(named, expected, "{case:?}");
            named.sort_unstable();
            assert_eq!(named, expected);
        }
    }

    /// R8 over R50: the first failing remote in name order is the one
    /// reported — `a` (GitLab) before `b` (userinfo), and swapped.
    #[test]
    fn first_failing_remote_in_name_order_is_reported() {
        let dir = init_repo();
        add_remote(
            dir.path(),
            "b",
            "https://u:SECRETTOKEN@github.com/acme/widget.git",
        );
        add_remote(
            dir.path(),
            "a",
            "https://gitlab.example.com/acme/widget.git",
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = classify(&repo).unwrap_err();
        assert!(
            matches!(err, MergeError::UnsupportedRemoteHost { ref name, .. } if name == "a"),
            "{err:?}"
        );
    }

    /// R50 (a): an empty-string `url`.
    #[test]
    fn remote_with_empty_string_url_is_remote_url_unreadable() {
        let dir = init_repo();
        git_fixture(dir.path(), &["config", "remote.origin.url", ""]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = classify(&repo).unwrap_err();
        assert!(
            matches!(err, MergeError::RemoteUrlUnreadable { ref name } if name == "origin"),
            "{err:?}"
        );
    }

    /// R50 (b): a second `url` value, and a `pushurl` naming the same repo.
    #[test]
    fn second_url_value_and_pushurl_are_unsupported() {
        let dir = init_repo();
        add_remote(dir.path(), "origin", "https://github.com/acme/widget.git");
        git_fixture(
            dir.path(),
            &[
                "config",
                "--add",
                "remote.origin.url",
                "https://github.com/other/widget.git",
            ],
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = classify(&repo).unwrap_err();
        assert!(
            matches!(
                err,
                MergeError::RemoteUrlUnsupported {
                    why: UnsupportedWhy::SecondUrlOrPushurl,
                    ..
                }
            ),
            "{err:?}"
        );

        let dir = init_repo();
        add_remote(dir.path(), "origin", "https://github.com/acme/widget.git");
        git_fixture(
            dir.path(),
            &[
                "config",
                "remote.origin.pushurl",
                "git@github.com:acme/widget.git",
            ],
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = classify(&repo).unwrap_err();
        assert!(
            matches!(
                err,
                MergeError::RemoteUrlUnsupported {
                    why: UnsupportedWhy::SecondUrlOrPushurl,
                    ..
                }
            ),
            "{err:?}"
        );
    }

    /// R50 (d), end to end over a real config: both keys at the local level.
    #[test]
    fn a_matching_rewrite_in_config_is_refused_naming_key_and_level() {
        for (key, spelt) in [
            ("insteadOf", "insteadOf"),
            ("pushInsteadOf", "pushInsteadOf"),
        ] {
            let dir = init_repo();
            add_remote(dir.path(), "origin", "https://github.com/acme/widget.git");
            git_fixture(
                dir.path(),
                &[
                    "config",
                    &format!("url.https://github.com/other/.{key}"),
                    "https://github.com/acme/",
                ],
            );
            let repo = git2::Repository::open(dir.path()).unwrap();
            let err = classify(&repo).unwrap_err();
            let line = err.stderr_line();
            assert!(line.starts_with("remote-url-unsupported:"), "{line}");
            assert!(
                line.contains(&format!("{spelt} at the local level")),
                "{line}"
            );
            assert!(!line.contains("://") && !line.contains('@'), "{line}");
        }
    }

    /// R11, revision 2 — a `fetch` refspec with no `url` key at all.
    #[test]
    fn remote_with_no_url_key_at_all_is_remote_unenumerable() {
        let dir = init_repo();
        git_fixture(
            dir.path(),
            &[
                "config",
                "remote.origin.fetch",
                "+refs/heads/*:refs/remotes/origin/*",
            ],
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = classify(&repo).unwrap_err();
        assert!(
            matches!(err, MergeError::RemoteUnenumerable { ref key } if key.contains("origin")),
            "{err:?}"
        );
    }

    /// The reconciliation must not false-positive on an ordinary remote.
    #[test]
    fn a_normal_fully_configured_remote_is_not_flagged_unenumerable() {
        let dir = init_repo();
        add_remote(dir.path(), "origin", "https://github.com/acme/w.git");
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert!(matches!(
            classify(&repo).map(|c| c.topology),
            Ok(Topology::GitHub(_))
        ));
    }

    /// Writes `[remote "<name>"]` sections straight into `.git/config` as
    /// bytes; `git remote add` rejects a non-UTF-8 name, the format does not.
    fn append_config(dir: &Path, bytes: &[u8]) {
        let config_path = dir.join(".git/config");
        let mut content = std::fs::read(&config_path).unwrap();
        content.extend_from_slice(bytes);
        std::fs::write(&config_path, &content).unwrap();
    }

    /// R11 — a non-UTF-8 remote name is enumerated, never dropped: it joins
    /// the set, so `origin` plus a second GitHub repository is refused
    /// naming both, the second rendered escaped.
    #[test]
    fn non_utf8_remote_name_is_counted_and_rendered_escaped() {
        let dir = init_repo();
        add_remote(dir.path(), "origin", "https://github.com/acme/widget.git");
        append_config(
            dir.path(),
            b"[remote \"\xff\"]\n\turl = https://github.com/acme/gadget.git\n",
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = classify(&repo).unwrap_err();
        let MergeError::RemoteShapeUnrecognised { remotes, .. } = &err else {
            panic!("{err:?}");
        };
        assert_eq!(
            remotes,
            &[
                remote_ref("origin", "acme/widget"),
                remote_ref("\\xff", "acme/gadget")
            ]
        );
    }

    /// ⛔ 5039 — a non-UTF-8 remote NAME must not defeat classification of a
    /// remote whose URL is readable and is genuinely GitHub.
    #[test]
    fn non_utf8_remote_name_with_a_github_url_is_detected_as_case_2() {
        let dir = init_repo();
        append_config(
            dir.path(),
            b"[remote \"\xff\"]\n\turl = https://github.com/acme/widget.git\n",
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert_eq!(
            classify(&repo).unwrap().topology,
            Topology::GitHub(remote_ref("\\xff", "acme/widget"))
        );
    }

    /// ⛔ 5039 M2 — a non-UTF-8 remote name with NO `url` key is
    /// `remote-unenumerable`, compared byte-wise.
    #[test]
    fn non_utf8_remote_name_with_no_url_key_is_remote_unenumerable() {
        let dir = init_repo();
        append_config(
            dir.path(),
            b"[remote \"\xff\"]\n\tfetch = +refs/heads/*:refs/remotes/orig/*\n",
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = classify(&repo).unwrap_err();
        assert!(
            matches!(err, MergeError::RemoteUnenumerable { .. }),
            "{err:?}"
        );
    }

    /// A remote name git accepts and libgit2's `find_remote` rejects (`a b`)
    /// classifies, because no remote is looked up by name.
    #[test]
    fn a_remote_name_with_a_space_classifies() {
        let dir = init_repo();
        append_config(
            dir.path(),
            b"[remote \"a b\"]\n\turl = https://github.com/acme/widget.git\n",
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert_eq!(
            classify(&repo).unwrap().topology,
            Topology::GitHub(remote_ref("a b", "acme/widget"))
        );
    }

    /// The topology module constructs no transport (R11's own AC).
    #[test]
    fn classify_never_touches_an_unreachable_remote() {
        let dir = init_repo();
        add_remote(
            dir.path(),
            "origin",
            "https://this-host-does-not-exist.invalid/o/r.git",
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = classify(&repo).unwrap_err();
        assert!(
            matches!(err, MergeError::UnsupportedRemoteHost { .. }),
            "{err:?}"
        );
    }

    // ─── R54: the role names ───

    /// Two remotes in the default layout, then `setup` writes the override.
    fn default_layout(setup: impl FnOnce(&Path)) -> TempDir {
        let dir = init_repo();
        add_remote(dir.path(), "upstream", "git@github.com:acme/widget.git");
        add_remote(dir.path(), "origin", "git@github.com:peter/widget.git");
        setup(dir.path());
        dir
    }

    fn roles_failure(dir: &TempDir) -> RolesFailure {
        let repo = git2::Repository::open(dir.path()).unwrap();
        match classify(&repo).unwrap_err() {
            MergeError::RemoteRolesInvalid { failed } => failed,
            other => panic!("expected remote-roles-invalid, got {other:?}"),
        }
    }

    fn set_local(dir: &Path, key: &str, value: &str) {
        git_fixture(dir, &["config", "--local", key, value]);
    }

    /// R54's classes, each from the entry that triggers it, with the variable
    /// or key the message names and the value only where R54 prints one.
    #[test]
    fn each_role_class_is_refused_with_its_own_failure() {
        let dir = default_layout(|d| set_local(d, "puck-roles.forks", "origin"));
        assert_eq!(
            roles_failure(&dir),
            RolesFailure::Keys {
                key: "puck-roles.forks".into()
            }
        );

        let dir = default_layout(|d| set_local(d, "puck-roles.x.fork", "origin"));
        assert_eq!(
            roles_failure(&dir),
            RolesFailure::Keys {
                key: "puck-roles.x.fork".into()
            }
        );

        let dir = default_layout(|d| {
            git_fixture(
                d,
                &["config", "--local", "--add", "puck-roles.fork", "origin"],
            );
            git_fixture(
                d,
                &["config", "--local", "--add", "puck-roles.fork", "origin"],
            );
        });
        assert_eq!(
            roles_failure(&dir),
            RolesFailure::Values {
                variable: RoleVariable::Fork
            }
        );

        for bad in ["-x", "a b", ".origin", "_origin", ""] {
            let dir = default_layout(|d| set_local(d, "puck-roles.fork", bad));
            assert_eq!(
                roles_failure(&dir),
                RolesFailure::Name {
                    variable: RoleVariable::Fork
                },
                "{bad:?}"
            );
        }

        let dir = default_layout(|d| set_local(d, "puck-roles.fork", "upstream"));
        assert_eq!(
            roles_failure(&dir),
            RolesFailure::Roles {
                name: "upstream".into(),
                variable: RoleVariable::Fork
            }
        );

        let dir = default_layout(|d| set_local(d, "puck-roles.canonical", "mirror"));
        assert_eq!(
            roles_failure(&dir),
            RolesFailure::Missing {
                variable: RoleVariable::Canonical,
                name: "mirror".into()
            }
        );
    }

    /// A bare variable (`fork` alone on a line) has no value and reads as
    /// true to git: `name`, and never a panic in the value read.
    #[test]
    fn a_bare_role_variable_is_failed_name_not_a_panic() {
        let dir = default_layout(|d| append_config(d, b"[puck-roles]\n\tfork\n"));
        assert_eq!(
            roles_failure(&dir),
            RolesFailure::Name {
                variable: RoleVariable::Fork
            }
        );
    }

    /// A bare entry elsewhere in config must not panic the URL pass either.
    #[test]
    fn a_bare_unrelated_variable_does_not_panic_classification() {
        let dir = default_layout(|d| append_config(d, b"[core]\n\tbareish\n"));
        let repo = git2::Repository::open(dir.path()).unwrap();
        classify(&repo).unwrap();
    }

    /// R54 (e) applies in a one-remote clone; (f) never checks a default.
    #[test]
    fn a_one_remote_clone_is_refused_only_for_an_override_that_cannot_apply() {
        let dir = init_repo();
        add_remote(dir.path(), "origin", "https://github.com/acme/widget.git");
        let repo = git2::Repository::open(dir.path()).unwrap();
        classify(&repo).unwrap();

        set_local(dir.path(), "puck-roles.canonical", "upstream");
        assert_eq!(
            roles_failure(&dir),
            RolesFailure::Missing {
                variable: RoleVariable::Canonical,
                name: "upstream".into()
            }
        );

        set_local(dir.path(), "puck-roles.canonical", "origin");
        assert_eq!(
            roles_failure(&dir),
            RolesFailure::Roles {
                name: "origin".into(),
                variable: RoleVariable::Canonical
            }
        );
    }

    /// R54 (a) before (b): an entry at another level is refused as `level`
    /// whatever else is wrong, and a local entry never is. Only the local
    /// level is writable from here; the global level is driven end to end by
    /// the acceptance suite, which sets a `HOME` for the tool's own process.
    #[test]
    fn the_first_failing_class_in_the_stated_order_is_reported() {
        // keys before values
        let dir = default_layout(|d| {
            append_config(
                d,
                b"[puck-roles]\n\tforks = x\n\tfork = origin\n\tfork = origin\n",
            );
        });
        assert!(matches!(roles_failure(&dir), RolesFailure::Keys { .. }));
        // values before name
        let dir = default_layout(|d| {
            append_config(d, b"[puck-roles]\n\tfork = origin\n\tfork = -x\n");
        });
        assert!(matches!(roles_failure(&dir), RolesFailure::Values { .. }));
        // name before roles
        let dir = default_layout(|d| {
            append_config(d, b"[puck-roles]\n\tfork = -x\n\tcanonical = -x\n");
        });
        assert!(matches!(roles_failure(&dir), RolesFailure::Name { .. }));
        // roles before missing
        let dir = default_layout(|d| {
            append_config(d, b"[puck-roles]\n\tfork = ghost\n\tcanonical = ghost\n");
        });
        assert!(matches!(roles_failure(&dir), RolesFailure::Roles { .. }));
    }

    /// R54's messages: the class, the key, the level `local`, the value only
    /// for `roles` and `missing`, a hostile subsection rendered byte by byte,
    /// and both remedies.
    #[test]
    fn role_messages_name_class_key_and_level_and_print_a_value_only_where_r54_does() {
        let dir = default_layout(|d| set_local(d, "puck-roles.fork", "-x"));
        let repo = git2::Repository::open(dir.path()).unwrap();
        let line = classify(&repo).unwrap_err().stderr_line();
        assert!(
            line.starts_with("remote-roles-invalid: failed: name"),
            "{line}"
        );
        assert!(
            line.contains("puck-roles.fork") && line.contains("local level"),
            "{line}"
        );
        assert!(
            !line.contains("-x"),
            "a failed (d) value was printed: {line}"
        );
        assert!(
            line.contains("git config --local --unset-all puck-roles.fork"),
            "{line}"
        );
        assert!(
            line.contains("git config --show-origin --get-regexp '^puck-roles\\.'"),
            "{line}"
        );
        assert_eq!(line.lines().count(), 1, "{line}");

        let dir = default_layout(|d| set_local(d, "puck-roles.fork", "upstream"));
        let repo = git2::Repository::open(dir.path()).unwrap();
        let line = classify(&repo).unwrap_err().stderr_line();
        assert!(
            line.contains("failed: roles") && line.contains("upstream"),
            "{line}"
        );
        assert!(line.contains("local level"), "{line}");

        let dir =
            default_layout(|d| append_config(d, b"[puck-roles \"a\x1bb\"]\n\tfork = origin\n"));
        let repo = git2::Repository::open(dir.path()).unwrap();
        let line = classify(&repo).unwrap_err().stderr_line();
        assert!(
            line.contains("failed: keys") && line.contains("\\x1b"),
            "{line}"
        );
        assert!(!line.contains('\u{1b}'), "{line:?}");
    }

    /// R54 never reads a value from a variable it did not resolve: the name
    /// class is the only gate, so a role name cannot be read as an option.
    #[test]
    fn the_role_name_class_begins_alphanumeric() {
        for ok in ["origin", "a", "A.b_c-d", "9lives"] {
            assert!(is_role_name(ok.as_bytes()), "{ok}");
        }
        for bad in ["", "-x", ".x", "_x", "a b", "a/b", "\u{e9}"] {
            assert!(!is_role_name(bad.as_bytes()), "{bad:?}");
        }
    }

    // ─── R53: the declaration ───

    const DECLARATION: &[u8] = b"landing = \"fork\"\ncanonical = \"acme/widget\"\n";

    /// A topology under R54's default role names, as `classify` returns it.
    fn by_default(topology: Topology) -> Classification {
        Classification {
            topology,
            roles: Roles::defaults(),
        }
    }

    fn fork_topology(canonical: &str, fork: &str) -> Topology {
        Topology::Fork {
            truth: remote_ref("upstream", canonical),
            push: remote_ref("origin", fork),
        }
    }

    #[test]
    fn no_entry_means_no_declaration_and_the_topology_is_returned_unchanged() {
        let dir = repo_with_main(&[]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let topology = fork_topology("acme/widget", "peter/widget");
        assert_eq!(
            read_declaration(&repo, by_default(topology.clone())).unwrap(),
            Classified {
                topology,
                roles: Roles::defaults(),
                declaration: Declaration::None
            }
        );
    }

    #[test]
    fn a_declaring_fork_whose_canonical_role_remote_is_canonical_is_declared() {
        let dir = repo_with_main(&[(DECLARATION_FILE, DECLARATION)]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let topology = fork_topology("acme/widget", "peter/widget");
        let classified = read_declaration(&repo, by_default(topology.clone())).unwrap();
        assert_eq!(classified.declaration, Declaration::Declared);
        assert_eq!(classified.topology, topology);
    }

    /// R53 (7) before (8): the defect the remedy for (8) cannot fix is
    /// reported first. The comparison is keyed on the canonical-role name
    /// (R54), `upstream` by default, so a single `origin` has nothing to
    /// compare.
    #[test]
    fn not_canonical_is_reported_before_fork_required() {
        let dir = repo_with_main(&[(DECLARATION_FILE, DECLARATION)]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = read_declaration(
            &repo,
            by_default(Topology::GitHub(remote_ref("upstream", "other/widget"))),
        )
        .unwrap_err();
        assert!(
            matches!(
                &err,
                MergeError::RemoteNotCanonical {
                    role_source: RoleSource::Default,
                    ..
                }
            ),
            "{err:?}"
        );
        // A single remote not named for the canonical role has nothing to
        // compare: (8).
        let err = read_declaration(
            &repo,
            by_default(Topology::GitHub(remote_ref("origin", "other/widget"))),
        )
        .unwrap_err();
        assert!(
            matches!(err, MergeError::RemoteForkRequired { .. }),
            "{err:?}"
        );
        let err = read_declaration(&repo, by_default(Topology::Local)).unwrap_err();
        assert!(
            matches!(err, MergeError::RemoteForkRequired { .. }),
            "{err:?}"
        );
    }

    /// R53 (7), R54: the comparison follows an override. A swapping override
    /// makes the fork's own remote the canonical-role remote, and the declared
    /// `canonical` refuses it — with the source marked `Override`.
    #[test]
    fn a_swapping_override_is_not_canonical_and_says_override() {
        let dir = repo_with_main(&[(DECLARATION_FILE, DECLARATION)]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        git_fixture(
            dir.path(),
            &[
                "remote",
                "add",
                "upstream",
                "git@github.com:acme/widget.git",
            ],
        );
        git_fixture(
            dir.path(),
            &["remote", "add", "origin", "git@github.com:peter/widget.git"],
        );
        git_fixture(
            dir.path(),
            &["config", "--local", "puck-roles.fork", "upstream"],
        );
        git_fixture(
            dir.path(),
            &["config", "--local", "puck-roles.canonical", "origin"],
        );
        let classification = classify(&repo).unwrap();
        let err = read_declaration(&repo, classification).unwrap_err();
        let MergeError::RemoteNotCanonical {
            remote,
            role_source,
            canonical,
        } = &err
        else {
            panic!("{err:?}");
        };
        assert_eq!(remote, &remote_ref("origin", "peter/widget"));
        assert_eq!(*role_source, RoleSource::Override);
        assert_eq!(canonical, "acme/widget");
        assert!(err.stderr_line().contains("override"), "{err}");
    }

    /// R53 (6): each class, in the order the parse establishes them.
    #[test]
    fn malformed_declarations_name_the_first_failing_class() {
        let cases: &[(&[u8], DeclarationFailure)] = &[
            (b"", DeclarationFailure::Keys),
            (b"\xff", DeclarationFailure::Utf8),
            (b"landing: fork", DeclarationFailure::Toml),
            (b"landing = \"fork\"\n", DeclarationFailure::Keys),
            (
                b"landing = \"fork\"\ncanonical = \"acme/widget\"\nmode = \"x\"\n",
                DeclarationFailure::Keys,
            ),
            (
                b"Landing = \"fork\"\ncanonical = \"acme/widget\"\n",
                DeclarationFailure::Keys,
            ),
            (
                b"landing = \"Fork\"\ncanonical = \"acme/widget\"\n",
                DeclarationFailure::Landing,
            ),
            (
                b"landing = [\"fork\"]\ncanonical = \"acme/widget\"\n",
                DeclarationFailure::Landing,
            ),
            // `landing` first by class even when `canonical` is also wrong.
            (
                b"landing = \"forks\"\ncanonical = \"acme\"\n",
                DeclarationFailure::Landing,
            ),
            (
                b"landing = \"fork\"\ncanonical = \"acme/widget/\"\n",
                DeclarationFailure::Canonical,
            ),
            (
                b"landing = \"fork\"\ncanonical = \"acme/..\"\n",
                DeclarationFailure::Canonical,
            ),
            (
                b"landing = \"fork\"\ncanonical = [\"acme/widget\"]\n",
                DeclarationFailure::Canonical,
            ),
        ];
        for (content, expected) in cases {
            assert_eq!(
                parse_declaration(content),
                Err(*expected),
                "{}",
                String::from_utf8_lossy(content)
            );
        }
        // Accepted spellings, `canonical` lowercased.
        for content in [
            &b"landing = 'fork'\ncanonical = 'Acme/Widget'\n"[..],
            b"\"landing\" = \"fork\"\n\"canonical\" = \"acme/widget\"\n",
            b"landing = \"fork\" # declared\r\ncanonical = \"acme/widget\" # declared\r\n",
            b"canonical = \"acme/widget\"\nlanding = \"fork\"",
        ] {
            assert_eq!(
                parse_declaration(content),
                Ok("acme/widget".to_string()),
                "{}",
                String::from_utf8_lossy(content)
            );
        }
    }

    /// R53 (4): the raw mode, not the normalised one.
    #[test]
    fn a_symlink_entry_is_failed_mode() {
        let dir = init_repo();
        std::os::unix::fs::symlink("target", dir.path().join(DECLARATION_FILE)).unwrap();
        git_fixture(dir.path(), &["add", DECLARATION_FILE]);
        git_fixture(
            dir.path(),
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.invalid",
                "commit",
                "-q",
                "-m",
                "base #1",
            ],
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = read_declaration(&repo, by_default(Topology::Local)).unwrap_err();
        assert!(
            matches!(
                err,
                MergeError::MergeDeclarationInvalid {
                    failed: DeclarationFailure::Mode
                }
            ),
            "{err:?}"
        );
    }

    /// R53 (1): a missing `main` carries the `truth:` line where a remote
    /// exists, and only then.
    #[test]
    fn trunk_missing_carries_the_truth_line_only_where_a_remote_exists() {
        let dir = init_repo();
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = read_declaration(
            &repo,
            by_default(Topology::GitHub(remote_ref("upstream", "acme/widget"))),
        )
        .unwrap_err();
        let text = err.stderr_line();
        assert!(text.starts_with("trunk-missing: "), "{text}");
        assert_eq!(text.lines().nth(1), Some("truth: upstream acme/widget"));
        assert_eq!(text.lines().count(), 2);
        let err = read_declaration(&repo, by_default(Topology::Local)).unwrap_err();
        assert_eq!(err.stderr_line().lines().count(), 1);
    }

    // ─── survivors of the hand trace: each limb must be able to fail ───

    /// R54: each limb of the per-variable checks fails for the canonical
    /// variable and for (f) on the fork variable, not only the ones the first
    /// tests happened to drive.
    #[test]
    fn each_limb_of_the_role_checks_can_fail_on_either_variable() {
        let dir = default_layout(|d| set_local(d, "puck-roles.fork", "ghost"));
        assert_eq!(
            roles_failure(&dir),
            RolesFailure::Missing {
                variable: RoleVariable::Fork,
                name: "ghost".into()
            }
        );
        let dir = default_layout(|d| {
            git_fixture(
                d,
                &[
                    "config",
                    "--local",
                    "--add",
                    "puck-roles.canonical",
                    "upstream",
                ],
            );
            git_fixture(
                d,
                &[
                    "config",
                    "--local",
                    "--add",
                    "puck-roles.canonical",
                    "upstream",
                ],
            );
        });
        assert_eq!(
            roles_failure(&dir),
            RolesFailure::Values {
                variable: RoleVariable::Canonical
            }
        );
        let dir = default_layout(|d| set_local(d, "puck-roles.canonical", "-x"));
        assert_eq!(
            roles_failure(&dir),
            RolesFailure::Name {
                variable: RoleVariable::Canonical
            }
        );
    }

    /// R50 (g) and R53 (6): `-`, `_` and `.` are in the name classes. Dropping
    /// one refuses every repository whose name carries it.
    #[test]
    fn the_name_classes_admit_dash_underscore_and_dot_and_refuse_a_dot_repo() {
        assert_eq!(
            check_url(b"git@github.com:a_b-c/d.e_f-g.git", &[]),
            Ok("a_b-c/d.e_f-g".to_string())
        );
        assert_eq!(
            check_url(b"https://github.com/acme/widget-core", &[]),
            Ok("acme/widget-core".to_string())
        );
        assert_eq!(
            check_url(b"https://github.com/acme/.", &[]),
            Err(UrlRefusal::Path)
        );
        assert_eq!(
            parse_declaration(b"landing = \"fork\"\ncanonical = \"A_b-c/D.e_f-g\"\n"),
            Ok("a_b-c/d.e_f-g".to_string())
        );
        assert_eq!(
            parse_declaration(b"landing = \"fork\"\ncanonical = \"acme/widget-core\"\n"),
            Ok("acme/widget-core".to_string())
        );
        assert_eq!(
            parse_declaration(b"landing = \"fork\"\ncanonical = \"acme/.\"\n"),
            Err(DeclarationFailure::Canonical)
        );
    }

    /// R50's order over one URL that fails two steps: (c) before (d) and (e),
    /// (d) before (e) and (f), (e) before (f), (f) before (g).
    #[test]
    fn check_url_runs_c_then_d_then_e_then_f_then_g() {
        let rewrite = |value: &'static [u8]| Rewrite {
            key: RewriteKey::InsteadOf,
            level: git2::ConfigLevel::Local,
            value,
        };
        let local_rewrite = |url: &[u8], value: &'static [u8]| check_url(url, &[rewrite(value)]);
        let rewritten = Err(UrlRefusal::Rewrite {
            key: RewriteKey::InsteadOf,
            level: "local",
        });
        // (c) before (d)
        assert_eq!(
            local_rewrite(b"https://u:T@github.com/acme/widget.git", b"https://u:"),
            Err(UrlRefusal::Userinfo)
        );
        // (c) before (e)
        assert_eq!(
            check_url(b"https://u:T@github.com:443/acme/widget.git", &[]),
            Err(UrlRefusal::Userinfo)
        );
        // (d) before (e)
        assert_eq!(
            local_rewrite(
                b"https://github.com:443/acme/widget.git",
                b"https://github.com:443/"
            ),
            rewritten
        );
        // (d) before (f)
        assert_eq!(
            local_rewrite(
                b"https://gitlab.example.com/acme/widget.git",
                b"https://gitlab.example.com/"
            ),
            rewritten
        );
        // (e) before (f)
        assert_eq!(
            check_url(b"https://gitlab.example.com:443/acme/widget.git", &[]),
            Err(UrlRefusal::Form)
        );
        // (f) before (g)
        assert_eq!(
            check_url(b"https://gitlab.example.com/acme", &[]),
            Err(UrlRefusal::Host("gitlab.example.com".to_string()))
        );
    }

    /// A bare `url` line and a bare rewrite key reach the row read without a
    /// panic and refuse: the first as unreadable, the second as a rewrite.
    #[test]
    fn a_bare_url_and_a_bare_rewrite_refuse_rather_than_panic() {
        let dir = init_repo();
        append_config(dir.path(), b"[remote \"origin\"]\n\turl\n");
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = classify(&repo).unwrap_err();
        assert!(
            matches!(err, MergeError::RemoteUrlUnreadable { ref name } if name == "origin"),
            "{err:?}"
        );

        let dir = init_repo();
        add_remote(dir.path(), "origin", "https://github.com/acme/widget.git");
        append_config(dir.path(), b"[url \"https://x.example/\"]\n\tinsteadOf\n");
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = classify(&repo).unwrap_err();
        assert!(
            matches!(
                err,
                MergeError::RemoteUrlUnsupported {
                    why: UnsupportedWhy::Rewrite {
                        key: RewriteKey::InsteadOf,
                        level: "local"
                    },
                    ..
                }
            ),
            "{err:?}"
        );
    }

    /// R50 (b): a `vcs` key refuses beside `pushurl`.
    #[test]
    fn a_vcs_key_refuses_as_the_second_url_or_pushurl_class_does() {
        let dir = init_repo();
        add_remote(dir.path(), "origin", "https://github.com/acme/widget.git");
        git_fixture(dir.path(), &["config", "remote.origin.vcs", "svn"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = classify(&repo).unwrap_err();
        assert!(
            matches!(
                err,
                MergeError::RemoteUrlUnsupported {
                    why: UnsupportedWhy::SecondUrlOrPushurl,
                    ..
                }
            ),
            "{err:?}"
        );
    }

    /// R11: an empty `XDG_CONFIG_HOME` refuses; a non-empty one does not.
    #[test]
    fn an_empty_xdg_config_home_refuses_and_a_non_empty_one_does_not() {
        let xdg = |value: &str| vec![(OsString::from("XDG_CONFIG_HOME"), OsString::from(value))];
        let err = check_environment(&xdg("")).unwrap_err();
        assert!(
            matches!(&err, MergeError::GitEnvUnsupported { present }
                if present == &["XDG_CONFIG_HOME (empty)"]),
            "{err:?}"
        );
        assert!(err.stderr_line().contains("unset for the whole procedure"));
        check_environment(&xdg("/tmp/x")).unwrap();
    }

    /// R11: `remote-unenumerable` renders the name byte by byte.
    #[test]
    fn an_unenumerable_remote_key_is_rendered_byte_by_byte() {
        let dir = init_repo();
        append_config(
            dir.path(),
            b"[remote \"a\x1b]0;x\x07b\"]\n\tfetch = +refs/heads/*:refs/remotes/x/*\n",
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        let line = classify(&repo).unwrap_err().stderr_line();
        assert!(line.starts_with("remote-unenumerable:"), "{line}");
        assert!(line.contains("\\x1b") && line.contains("\\x07"), "{line}");
        assert!(
            !line.contains('\u{1b}') && !line.contains('\u{7}'),
            "{line:?}"
        );
    }
}
