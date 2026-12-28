//! Text helpers shared by the config readers and `puck home`: what a refusal may
//! echo from a file (R16, `docs/specs/2026-10-16-puck-home.md`) and where in it.

/// The 1-based line holding byte offset `byte`; line 1 when it is out of range.
pub(crate) fn line_at(text: &str, byte: usize) -> usize {
    text.get(..byte)
        .map_or(1, |head| head.matches('\n').count() + 1)
}

/// Text made safe to echo in a refusal: control characters (ESC, newline)
/// become `\u{..}`-style escapes, so a hostile key or name can neither drive
/// the terminal nor start a second stderr line. Callers echo file text (the
/// list, R16's file) and argv (`create`, `adopt`). Control characters only:
/// Cf and Zl pass, which is why `launch` and `delete` flatten instead.
pub(crate) fn escaped(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            if c.is_control() {
                c.escape_default().collect::<Vec<_>>()
            } else {
                vec![c]
            }
        })
        .collect()
}

/// The first line holding `needle` as plain text, lines that are wholly a
/// comment skipped (R16, which R1's callers also get). Not a key parser: a
/// trailing comment or a longer key containing `needle` can still match.
pub(crate) fn line_of(text: &str, needle: &str) -> usize {
    text.lines()
        .position(|line| !line.trim_start().starts_with('#') && line.contains(needle))
        .map_or(1, |index| index + 1)
}
