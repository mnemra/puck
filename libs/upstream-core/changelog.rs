//! The changelog reader (R5): a file is a preamble plus blocks delimited
//! by a lenient version heading; a block runs from the start of its
//! heading line to the byte before the next heading or end of file; any
//! other line — including a `## ` line that is not a version heading — is
//! content and belongs to the block (or preamble) it falls inside, never a
//! boundary of its own (Warden H1: a strict pattern jammed every range on
//! one stray line among 397 headings; M-C: a strict `$`-anchored pattern
//! would fold a decorated heading like `## 2.1.275 (2026-09-20)` into its
//! neighbour's block instead of recognising it).
//!
//! No byte inside a block is normalised, re-wrapped, trimmed or reordered
//! anywhere in this module — every block and the preamble are returned as
//! direct substring slices of the parsed source (`Block::text` and
//! `Changelog::preamble` never pass through anything but `str::get`; this
//! is a review record, not a grep, per T3's own acceptance criterion).

use std::fmt;

use crate::version::Version;

/// The lenient heading prefix: two `#` characters and one space. A line
/// starting with this prefix is either a version heading or a stray `## `
/// line R7 reports by line number — never silently absorbed as ordinary
/// content of a different shape.
const HEADING_PREFIX: &str = "## ";

/// One parsed block: its heading version and the byte range `[start, end)`
/// into the source it owns, heading line included.
struct ParsedBlock {
    version: Version,
    start: usize,
    end: usize,
    /// 1-based line numbers, within `[start, end)`, of `## ` lines that are
    /// not version headings (R5, R7's WARNING).
    stray_lines: Vec<usize>,
}

/// A changelog: a preamble plus its version blocks, in file order.
///
/// Construction never fails — a file with no headings is one preamble and
/// zero blocks, so a range query against it always returns an empty
/// result rather than an error (the caller renders that as
/// `0 changelog heading(s)`, R4 rule 5).
pub struct Changelog {
    source: String,
    preamble_end: usize,
    preamble_stray: Vec<usize>,
    blocks: Vec<ParsedBlock>,
}

/// One version block in file order: its version and the exact text of its
/// region (heading line included), a direct slice of the source — never
/// normalised, re-wrapped, trimmed or reordered (R5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block<'a> {
    pub version: Version,
    pub text: &'a str,
}

/// A `## ` line that is not a version heading — content, per R5, that
/// belongs to its enclosing block rather than starting one of its own.
/// Carried with its 1-based line number for R7's WARNING line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct NonHeadingLine {
    pub line_number: usize,
}

/// The result of a `(from, to]` range query (R5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeResult<'a> {
    /// Blocks with `from < version <= to`, in file order.
    pub blocks: Vec<Block<'a>>,
    /// Stray `## ` lines inside the preamble and the in-range blocks,
    /// ascending by line number (R5, R7).
    pub non_heading_lines: Vec<NonHeadingLine>,
}

impl Changelog {
    /// Parses `source` into a preamble and its version blocks.
    #[must_use]
    pub fn parse(source: String) -> Self {
        let starts = line_starts(&source);
        let mut preamble_stray: Vec<usize> = Vec::new();
        let mut blocks: Vec<ParsedBlock> = Vec::new();

        for (idx, &start) in starts.iter().enumerate() {
            let end = starts.get(idx + 1).copied().unwrap_or(source.len());
            // Every offset in `starts` sits right after a `\n` (or is 0),
            // and `\n` (0x0A) never occurs as a UTF-8 continuation byte, so
            // this range is always a valid char boundary; `unwrap_or_default`
            // is a panic-free fallback for an invariant that should never
            // fail, not a substitute for checking it.
            let line = source.get(start..end).unwrap_or_default();
            let line_no = idx + 1;

            if let Some(version) = parse_heading(line) {
                blocks.push(ParsedBlock {
                    version,
                    start,
                    end: source.len(),
                    stray_lines: Vec::new(),
                });
            } else if line.starts_with(HEADING_PREFIX) {
                match blocks.last_mut() {
                    Some(block) => block.stray_lines.push(line_no),
                    None => preamble_stray.push(line_no),
                }
            }
        }

        // Patch each block's provisional `end` (the file's own length) to
        // the next block's start; the last block keeps running to the end
        // of the file.
        let block_count = blocks.len();
        for i in 0..block_count {
            let Some(next_start) = blocks.get(i + 1).map(|b| b.start) else {
                continue;
            };
            if let Some(block) = blocks.get_mut(i) {
                block.end = next_start;
            }
        }

        let preamble_end = blocks.first().map_or(source.len(), |b| b.start);

        Self {
            source,
            preamble_end,
            preamble_stray,
            blocks,
        }
    }

    /// The file's preamble: every byte before the first heading.
    #[must_use]
    pub fn preamble(&self) -> &str {
        self.source.get(..self.preamble_end).unwrap_or_default()
    }

    /// Every block in file order, regardless of range. `preamble()`
    /// followed by these, concatenated in order, reconstructs the parsed
    /// source byte-for-byte (S-PARSE-1).
    pub fn all_blocks(&self) -> impl Iterator<Item = Block<'_>> {
        self.blocks.iter().map(|b| self.block_view(b))
    }

    /// The number of version blocks (S-PARSE-1).
    #[must_use]
    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    /// The version of the first (topmost, file-order) heading — `#3336`
    /// R6 reads this to decide whether a source is current enough to
    /// serve as the changelog for a live version. `None` when the file
    /// has no headings at all (an empty changelog, or preamble-only).
    #[must_use]
    pub fn first_heading_version(&self) -> Option<Version> {
        self.blocks.first().map(|b| b.version)
    }

    /// Blocks with `from < version <= to`, in file order, plus every stray
    /// `## ` line inside the preamble and those blocks, ascending by line
    /// number (R5, R7).
    #[must_use]
    pub fn range(&self, from: Version, to: Version) -> RangeResult<'_> {
        let mut non_heading_lines: Vec<NonHeadingLine> = self
            .preamble_stray
            .iter()
            .map(|&line_number| NonHeadingLine { line_number })
            .collect();

        let mut blocks = Vec::new();
        for block in &self.blocks {
            if block.version > from && block.version <= to {
                blocks.push(self.block_view(block));
                non_heading_lines.extend(
                    block
                        .stray_lines
                        .iter()
                        .map(|&line_number| NonHeadingLine { line_number }),
                );
            }
        }
        non_heading_lines.sort();

        RangeResult {
            blocks,
            non_heading_lines,
        }
    }

    fn block_view(&self, block: &ParsedBlock) -> Block<'_> {
        Block {
            version: block.version,
            text: self.source.get(block.start..block.end).unwrap_or_default(),
        }
    }
}

impl fmt::Debug for Changelog {
    /// Deliberately not `derive(Debug)`: `source` can be hundreds of
    /// kilobytes (the real changelog is ~700 KB), and a debug print of the
    /// whole file is never what a caller wants.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Changelog")
            .field("block_count", &self.blocks.len())
            .field("source_len", &self.source.len())
            .finish()
    }
}

/// `[0, line_starts(content)[1], line_starts(content)[2], ...]` — the byte
/// offset of the start of every line in `content`, so line `i` (0-based) is
/// `content[line_starts[i]..line_starts.get(i + 1).unwrap_or(content.len())]`,
/// newline included when present.
fn line_starts(content: &str) -> Vec<usize> {
    let mut starts = vec![0];
    for (i, byte) in content.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(i + 1);
        }
    }
    starts
}

/// Attempts to parse a version heading from `line` under R5's lenient
/// pattern `^## ([0-9]+)\.([0-9]+)\.([0-9]+)\b` — trailing text after the
/// triple (a date, a decoration) is permitted; the line need not consist of
/// nothing else (S-PARSE-4).
fn parse_heading(line: &str) -> Option<Version> {
    let rest = line.strip_prefix(HEADING_PREFIX)?;
    let (major, rest) = take_digits(rest)?;
    let rest = rest.strip_prefix('.')?;
    let (minor, rest) = take_digits(rest)?;
    let rest = rest.strip_prefix('.')?;
    let (patch, rest) = take_digits(rest)?;

    // `\b`: the character right after the triple, if any, must not
    // continue a "word" (alphanumeric or `_`) — `## 2.1.2740` is not a
    // match for `2.1.274`, but `## 2.1.274 (2026-09-20)` and a bare
    // `## 2.1.274` both are.
    let boundary_ok = rest
        .chars()
        .next()
        .is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
    if !boundary_ok {
        return None;
    }

    Some(Version::new(major, minor, patch))
}

/// Consumes a run of one or more ASCII digits from the start of `s`,
/// returning the parsed value and the remainder. `None` when `s` does not
/// start with a digit.
fn take_digits(s: &str) -> Option<(u64, &str)> {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    if end == 0 {
        return None;
    }
    let digits = s.get(..end)?;
    let rest = s.get(end..)?;
    let value: u64 = digits.parse().ok()?;
    Some((value, rest))
}

#[cfg(test)]
mod tests {
    use super::{Changelog, parse_heading};
    use crate::version::Version;

    /// R5, S-PARSE-4: a decorated heading above a plain one is its own
    /// block, and that block contains only its own lines — a strict
    /// `$`-anchored pattern would instead fold `2.1.275`'s entry into
    /// `2.1.274`'s block (Warden M-C).
    #[test]
    fn s_parse_4() {
        let source = "# Changelog\n\n\
                       ## 2.1.275 (2026-09-20)\n\n\
                       - item a\n\n\
                       ## 2.1.274\n\n\
                       - item b\n"
            .to_string();
        let changelog = Changelog::parse(source);

        assert_eq!(changelog.block_count(), 2);
        let blocks: Vec<_> = changelog.all_blocks().collect();
        let first = blocks.first().expect("two blocks were asserted above");
        assert_eq!(first.version, Version::new(2, 1, 275));
        assert_eq!(
            first.text, "## 2.1.275 (2026-09-20)\n\n- item a\n\n",
            "the 2.1.275 block must hold only its own lines, not 2.1.274's"
        );
        let second = blocks.get(1).expect("two blocks were asserted above");
        assert_eq!(second.version, Version::new(2, 1, 274));
        assert_eq!(second.text, "## 2.1.274\n\n- item b\n");
    }

    /// R5, S-PARSE-2: a stray `## ` line between two headings belongs to
    /// the preceding block, and the range query reports it by line number
    /// only when that block is in range.
    #[test]
    fn s_parse_2() {
        let source = "# Changelog\n\n\
                       ## 2.1.274\n\n\
                       - item\n\n\
                       ## Unreleased\n\n\
                       ## 2.1.273\n\n\
                       - item\n\n\
                       ## 2.1.272\n\n\
                       - item\n\n\
                       ## 2.1.271\n\n\
                       - item\n"
            .to_string();
        let changelog = Changelog::parse(source);
        assert_eq!(changelog.block_count(), 4);

        // "## Unreleased" is line 7 (1-based): 1 "# Changelog", 2 blank,
        // 3 "## 2.1.274", 4 blank, 5 "- item", 6 blank, 7 "## Unreleased".
        let in_range = changelog.range(Version::new(2, 1, 272), Version::new(2, 1, 274));
        assert_eq!(in_range.blocks.len(), 2, "2.1.273 and 2.1.274 are in range");
        assert_eq!(
            in_range.non_heading_lines.len(),
            1,
            "the stray line sits inside the in-range 2.1.274 block"
        );
        let stray = in_range
            .non_heading_lines
            .first()
            .expect("length asserted above");
        assert_eq!(stray.line_number, 7);

        let out_of_range = changelog.range(Version::new(2, 1, 270), Version::new(2, 1, 272));
        assert!(
            out_of_range.non_heading_lines.is_empty(),
            "2.1.274's block, holding the stray line, is not in this range"
        );
    }

    /// R5: `parse_heading` accepts the bare triple and a decorated one, and
    /// rejects a line whose leading digits continue past the word boundary
    /// or that is missing a component.
    #[test]
    fn parse_heading_boundary_cases() {
        assert_eq!(parse_heading("## 2.1.274"), Some(Version::new(2, 1, 274)));
        assert_eq!(
            parse_heading("## 2.1.274 (2026-09-20)"),
            Some(Version::new(2, 1, 274))
        );
        assert_eq!(
            parse_heading("## 2.1.2740"),
            Some(Version::new(2, 1, 2740)),
            "the patch run is greedy: 2740 is one number, matching the regex's own \\d+ greediness"
        );
        assert_eq!(
            parse_heading("## 2.1.274x"),
            None,
            "a word character right after the triple breaks the \\b boundary"
        );
        assert_eq!(parse_heading("## 2.1"), None, "missing the patch component");
        assert_eq!(parse_heading("## Unreleased"), None, "not a triple at all");
        assert_eq!(
            parse_heading("### 2.1.274"),
            None,
            "three hashes, not the heading prefix"
        );
        assert_eq!(
            parse_heading("##2.1.274"),
            None,
            "no space after the hashes"
        );
    }

    /// `#3336` R6: `first_heading_version` is the topmost (file-order)
    /// heading, used to decide whether a source is current for the live
    /// version — `None` on a preamble-only file.
    #[test]
    fn first_heading_version_is_the_topmost_block() {
        let source = "# Changelog\n\n## 2.1.274\n\n- a\n\n## 2.1.273\n\n- b\n".to_string();
        let changelog = Changelog::parse(source);
        assert_eq!(
            changelog.first_heading_version(),
            Some(Version::new(2, 1, 274))
        );

        let empty = Changelog::parse("# Changelog\n\nNothing shipped yet.\n".to_string());
        assert_eq!(empty.first_heading_version(), None);
    }

    /// R5: a file with zero headings is one empty preamble-only parse, not
    /// an error — every requested range on it is empty.
    #[test]
    fn no_headings_is_all_preamble() {
        let changelog = Changelog::parse("# Changelog\n\nNothing shipped yet.\n".to_string());
        assert_eq!(changelog.block_count(), 0);
        assert_eq!(
            changelog.preamble(),
            "# Changelog\n\nNothing shipped yet.\n"
        );
        let range = changelog.range(Version::new(0, 0, 0), Version::new(9, 9, 9));
        assert!(range.blocks.is_empty());
        assert!(range.non_heading_lines.is_empty());
    }

    /// R5: a stray `## ` line before the first real heading is preamble
    /// content, tracked and reported the same way a stray line inside a
    /// block is.
    #[test]
    fn stray_line_in_preamble_is_reported() {
        let source = "# Changelog\n\n## Overview\n\n## 2.1.274\n\n- item\n".to_string();
        let changelog = Changelog::parse(source);
        assert_eq!(changelog.block_count(), 1);
        assert_eq!(changelog.preamble(), "# Changelog\n\n## Overview\n\n");
        let range = changelog.range(Version::new(0, 0, 0), Version::new(2, 1, 274));
        assert_eq!(range.non_heading_lines.len(), 1);
        let stray = range
            .non_heading_lines
            .first()
            .expect("length asserted above");
        assert_eq!(
            stray.line_number, 3,
            "\"## Overview\" is the file's third line"
        );
    }

    /// R5: `range` excludes the lower endpoint and includes the upper one
    /// — `(from, to]`, not `[from, to]` or `[from, to)`.
    #[test]
    fn range_endpoints_are_exclusive_then_inclusive() {
        let source = "# Changelog\n\n\
                       ## 2.1.3\n\n- c\n\n\
                       ## 2.1.2\n\n- b\n\n\
                       ## 2.1.1\n\n- a\n"
            .to_string();
        let changelog = Changelog::parse(source);

        let exact_to = changelog.range(Version::new(2, 1, 1), Version::new(2, 1, 2));
        assert_eq!(
            exact_to
                .blocks
                .iter()
                .map(|b| b.version)
                .collect::<Vec<_>>(),
            vec![Version::new(2, 1, 2)],
            "from is excluded, to is included"
        );

        let both_ends_present = changelog.range(Version::new(2, 1, 0), Version::new(2, 1, 3));
        assert_eq!(
            both_ends_present
                .blocks
                .iter()
                .map(|b| b.version)
                .collect::<Vec<_>>(),
            vec![
                Version::new(2, 1, 3),
                Version::new(2, 1, 2),
                Version::new(2, 1, 1)
            ],
            "blocks come back in file order (newest-first here), never re-sorted"
        );
    }

    /// R5: neither endpoint of a range needs a heading of its own — the
    /// range is the headings *present* with `reviewed < v <= live`. This is
    /// the install-day shape (17 of 234 published 2.1.x versions ship no
    /// changelog heading): live `2.1.242` has none, reviewed `2.1.240` has
    /// none, and the range still returns the one heading that is present.
    /// An implementation that located a heading for `to` (or `from`) and
    /// sliced from there would return zero blocks here instead of one.
    #[test]
    fn range_handles_endpoints_with_no_heading_of_their_own() {
        let source = "# Changelog\n\n\
                       ## 2.1.241\n\n- item\n\n\
                       ## 2.1.239\n\n- item\n"
            .to_string();
        let changelog = Changelog::parse(source);

        let result = changelog.range(Version::new(2, 1, 240), Version::new(2, 1, 242));
        assert_eq!(
            result.blocks.iter().map(|b| b.version).collect::<Vec<_>>(),
            vec![Version::new(2, 1, 241)],
            "2.1.241 is the only heading present in (2.1.240, 2.1.242]; \
             neither endpoint has a heading of its own"
        );
    }

    /// R5: nothing inside a block is normalised, re-wrapped, trimmed or
    /// reordered — trailing whitespace on a bullet line and blank lines
    /// inside a block survive untouched.
    #[test]
    fn block_bytes_are_untouched() {
        let source = "# Changelog\n\n## 1.0.0\n\n- has trailing space \n\n\n- second\n".to_string();
        let changelog = Changelog::parse(source.clone());
        let block = changelog
            .all_blocks()
            .next()
            .expect("one block was declared");
        let reconstructed = format!("{}{}", changelog.preamble(), block.text);
        assert_eq!(reconstructed, source);
        assert!(block.text.contains("- has trailing space \n"));
    }
}
