# bdd — Rust

## Contents

- Unit tests — in-module tests, error variants, property tests
- Generated expectations — trycmd and insta, guards for an existing Rust suite

## Unit tests

Unit tests sit beside the code, in a `#[cfg(test)]` module, one scenario per `#[test]` function, named for
the behaviour. Write the test, run `cargo test <name>` and see it fail on the assertion, then implement.

```rust
#[cfg(test)]
mod tests {
    use super::*;

    // R-3: a record without a name is rejected, naming the field.
    #[test]
    fn rejects_record_without_name() {
        // Given a draft with every field but the name
        let draft = Draft { name: None, ..Draft::example() };
        // When it is validated
        let err = validate(&draft).unwrap_err();
        // Then the error names the missing field
        assert_eq!(err, Error::MissingField("name"));
    }
}
```

- **Match the error by variant and payload.** Where the error type does not implement `PartialEq`, use
  `assert!(matches!(&err, Error::MissingField(f) if f == "name"), "{err:?}")` — matching on `&err` lets a
  `String` payload compile, and the message prints the actual value on failure.
- **A `#[should_panic]` test names the panic**: `#[should_panic(expected = "index out of range")]`. A bare
  one passes on any panic, including one from setup.
- **Tests that touch process-global state** (environment variables, the current directory) are serialised
  or moved to their own test binary; under the default parallel runner they pass alone and flake together.

**Property tests.** Where `proptest` (or `quickcheck`) is already a dev-dependency, use it:

```rust
proptest! {
    // R-7: encode and decode round-trip for every valid record.
    #[test]
    fn encode_decode_round_trips(name in "[a-z]{1,40}", count in 0u32..10_000) {
        let rec = Record { name, count };
        prop_assert_eq!(decode(&encode(&rec)).unwrap(), rec);
    }
}
```

Where it is not, a seeded loop in plain std carries the same property without a dependency:

```rust
#[test]
fn decode_never_panics_on_arbitrary_bytes() {
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15; // fixed seed: a failure reproduces
    for _ in 0..10_000 {
        let len = (next(&mut state) % 64) as usize;
        let bytes: Vec<u8> = (0..len).map(|_| next(&mut state) as u8).collect();
        let _ = decode(&bytes); // the property: returns, never panics
    }
}

fn next(state: &mut u64) -> u64 {
    // xorshift64
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}
```

## Generated expectations

These guards are for an EXISTING Rust suite a repository already has; a new edge test is Python, and such a
suite moves to the Python edge suite or into the module when a change touches it (canon P-TDDPairs).
`trycmd` (case files as data) and `insta` (snapshots) apply only where the repository already uses them.
Both can write their own expectations — `TRYCMD=overwrite`, `cargo insta accept` — which records what the
code does rather than what the spec says. Make the runner refuse it, so the only route to a regenerated
expectation is lifting the guard inside a diff that is reviewed against the spec:

```rust
#[test]
fn cli_cases() {
    assert!(std::env::var_os("TRYCMD").is_none(), "TRYCMD is set: expectations are spec-derived, never overwritten");
    trycmd::TestCases::new().case("tests/cases/*.toml");
}
```

Reconcile the case files against the plan's ids as well: a case that never runs does not go red.
