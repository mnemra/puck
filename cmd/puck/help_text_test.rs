//! What `puck --help` shows someone who has never seen this repository: no task or
//! requirement numbers, and no subcommand left out of the list.

use clap::{Command, CommandFactory};

use crate::Cli;

/// A task number (`#123`), a requirement or finding id (`R28`, `R-4`, `F10`, `D16`,
/// `D-2`, `DS-2`, `KG-1`, `LD-2`, `AC5`, `T9`, `S-ACK-6`), or a section mark.
fn private_reference(text: &str) -> Option<String> {
    let digit = |s: &str| s.starts_with(|c: char| c.is_ascii_digit());
    if text.contains('§') {
        return Some("§".to_owned());
    }
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '#' || c == '-'))
        .find(|word| {
            let parts: Vec<&str> = word.split('-').collect();
            let task = word.split('#').skip(1).any(digit);
            let id = parts.iter().enumerate().any(|(i, part)| {
                let next = parts.get(i + 1).is_some_and(|n| digit(n));
                part.strip_prefix(['R', 'F', 'D', 'T']).is_some_and(digit)
                    || part.strip_prefix("AC").is_some_and(digit)
                    || (matches!(*part, "R" | "F" | "D" | "DS" | "KG" | "LD" | "AC" | "CC") && next)
                    || (*part == "S"
                        && i + 2 < parts.len()
                        && parts.last().is_some_and(|n| digit(n)))
            });
            task || id
        })
        .map(str::to_owned)
}

/// Every command in the tree, hidden ones included, with its path.
fn walk(path: &str, command: &mut Command, found: &mut Vec<(String, String)>) {
    let short = command.render_help().to_string();
    let long = command.render_long_help().to_string();
    found.push((path.to_owned(), format!("{short}\n{long}")));
    for sub in command.get_subcommands_mut() {
        walk(&format!("{path} {}", sub.get_name()), sub, found);
    }
}

#[test]
fn the_detector_flags_each_reference_shape_and_passes_ordinary_text() {
    for dirty in [
        "(#3336)",
        "`#3336`/`#3660`",
        "R28:",
        "(R11)",
        "R-4",
        "(F10)",
        "(D16)",
        "(LD-2)",
        "S-DOCS-2",
        "R14/P-Check",
        "DS-2",
        "D-2",
        "KG-1",
        "AC5",
        "T9",
    ] {
        assert!(private_reference(dirty).is_some(), "missed {dirty}");
    }
    for clean in [
        "exit 2",
        "a 500-line cap",
        "SHA-256",
        "UTF-8",
        "`[a-z0-9][a-z0-9-]{0,62}`",
        "MAJOR.MINOR.PATCH",
        "--from",
        "`#NNN`",
    ] {
        assert_eq!(private_reference(clean), None, "flagged {clean}");
    }
}

#[test]
fn no_help_text_carries_a_task_or_requirement_number() {
    let mut root = Cli::command();
    root.build();
    let mut found = Vec::new();
    walk("puck", &mut root, &mut found);

    // The walk reached nested verbs, so an empty result below means clean text.
    for reached in ["puck merge land", "puck hook resume-guard"] {
        assert!(
            found.iter().any(|(path, _)| path == reached),
            "walk missed {reached}"
        );
    }
    let dirty: Vec<String> = found
        .iter()
        .filter_map(|(path, text)| private_reference(text).map(|hit| format!("{path}: {hit}")))
        .collect();
    assert!(
        dirty.is_empty(),
        "private references in help:\n{}",
        dirty.join("\n")
    );
}

#[test]
fn no_subcommand_is_hidden() {
    let command = Cli::command();
    let mut pending = vec![("puck".to_owned(), &command)];
    let mut visited = Vec::new();
    let mut hidden = Vec::new();
    while let Some((path, node)) = pending.pop() {
        for sub in node.get_subcommands() {
            let path = format!("{path} {}", sub.get_name());
            if sub.is_hide_set() {
                hidden.push(path.clone());
            }
            visited.push(path.clone());
            pending.push((path, sub));
        }
    }
    assert!(
        visited.iter().any(|path| path == "puck merge land"),
        "positive control: the walk missed `puck merge land`"
    );
    assert_eq!(hidden, Vec::<String>::new());
}
