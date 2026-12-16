# strong-migrations

[![CI](https://github.com/Bindles/strong-migrations/actions/workflows/ci.yml/badge.svg)](https://github.com/Bindles/strong-migrations/actions/workflows/ci.yml)

Migration safety checker for Rust, shaped like the `strong_migrations` gem: classify operations as safe or dangerous, explain why, suggest a safer path and allowlist reviewed operations.

**Ports:** the `strong_migrations` gem.

Part of [#rustports](https://github.com/Bindles/bindles#rust-ports-rustports).

Online: [GitHub][port-repo] · [Docs][port-docs] ·
[How and why][port-blog] · [Map][port-map].

[port-repo]: https://github.com/Bindles/strong-migrations
[port-docs]: https://bindles-rust-ports-7k5h3q.freebuff.site/docs/strong-migrations
[port-blog]: https://bindles-rust-ports-7k5h3q.freebuff.site/blog/strong-migrations-how-and-why
[port-map]: https://github.com/Bindles/bindles#rust-ports-rustports

## Install

Not on crates.io yet. Use a git dependency:

```toml
[dependencies]
strong-migrations = { git = "https://github.com/Bindles/strong-migrations" }
```

Not on crates.io yet. Use a path dependency:

Zero dependencies.

## Quick start

```rust
use strong_migrations::{Checker, Operation, Safety};

let checker = Checker::new();
let safe = checker.check(&Operation::AddColumn {
    table: "users".to_string(),
    column: "bio".to_string(),
    default: None,
    nullable: true,
});
assert_eq!(safe.safety, Safety::Safe);
let dangerous = checker.check(&Operation::RemoveColumn {
    table: "users".to_string(),
    column: "bio".to_string(),
});
assert_eq!(dangerous.safety, Safety::Dangerous);
assert!(dangerous.safer_alternative.is_some());
```

## API

- `Operation`: `AddColumn`, `RemoveColumn`, `RenameColumn`, `ChangeColumn`, `AddIndex`, `RemoveIndex`, `AddReference`, `Execute`; `name()` returns the allowlist key.
- `Checker::new`, `allow(name)`, `allow_all(names)`, `check`, `check_all`, `is_safe`.
- `Finding { operation, safety, reason, safer_alternative, allowlisted }`.
- `Safety`: `Safe` or `Dangerous`.

## Behaviour notes

- `AddColumn` is safe only when it has no default and is nullable. Any default, or `NOT NULL` without a default, is dangerous.
- `AddIndex` is safe when `concurrently` is true or `algorithm` is `concurrently` (case-insensitive). `RemoveIndex` is safe only with `concurrently`.
- `AddReference` is safe without a foreign key; foreign keys are dangerous.
- Remove, rename and type-change operations, and raw `Execute` SQL, are dangerous.
- An allowlisted operation name returns `Safety::Safe` with `allowlisted = true`, reason `allowed by the caller's allowlist` and no alternative.

## Divergences and limits

- Static checker only: no database connection, SQL parsing, Rails migration runner or automatic rewrite.
- Every dangerous finding has a static reason and alternative. Zero runtime dependencies. MSRV 1.85.

## Tests

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

## License

MIT. See [LICENSE](LICENSE).
