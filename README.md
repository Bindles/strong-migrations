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

| Item | Description |
|---|---|
| `Operation` | One migration operation: `AddColumn`, `RemoveColumn`, `RenameColumn`, `ChangeColumn`, `AddIndex`, `RemoveIndex`, `AddReference`, or `Execute`. |
| `Operation::name()` | Return the stable allowlist key for the operation. |
| `Safety` | `Safe` or `Dangerous`. |
| `Finding { operation, safety, reason, safer_alternative, allowlisted }` | Result of checking one operation. `operation` is a clone of the checked operation. |
| `Checker::new()` / `Checker::default()` | Create a checker with an empty allowlist. |
| `Checker::allow(name)` | Return a checker with one operation name appended to its allowlist. |
| `Checker::allow_all(names)` | Append several operation names to the allowlist in place. |
| `Checker::check(&Operation)` | Classify one operation and return its `Finding`. |
| `Checker::check_all(&[Operation])` | Check operations in order and return one finding per operation. |
| `Checker::is_safe(&Operation)` | Return `true` when `check` reports `Safety::Safe`. |
| `Checker.allowlist` | Public `Vec<String>` of allowlisted operation names. |

## Behaviour notes

- `Operation::name()` returns: `add_column`, `remove_column`, `rename_column`, `change_column`, `add_index`, `remove_index`, `add_reference` and `execute`.
- Allowlist matching is exact and case-sensitive. `EXECUTE` does not allow `execute`. The allowlist is checked before classification.
- An allowlisted operation returns `Safety::Safe`, `allowlisted = true`, reason `allowed by the caller's allowlist`, and `safer_alternative = None`. This applies to operations that would otherwise be safe as well as dangerous ones.
- `AddColumn` is safe only when `default` is `None` and `nullable` is `true`. Any default is dangerous because adding a column with a default can rewrite the table; a `NOT NULL` column without a default is dangerous because existing rows have no value.
- `AddIndex` is safe when `concurrently` is `true` or when `algorithm` is `concurrently` ignoring ASCII case. An algorithm with extra whitespace, such as `" concurrently "`, is not treated as safe. `RemoveIndex` is safe only when `concurrently` is `true`.
- `AddReference` is safe when `foreign_key` is `false`; adding the foreign key with the reference is dangerous because validation can lock writes.
- `RemoveColumn`, `RenameColumn`, `ChangeColumn` and `Execute` are always dangerous unless allowlisted.
- Every dangerous non-allowlisted finding has a non-empty static reason and a `Some` safer alternative. Safe non-allowlisted findings have `None` as the alternative. `check_all` preserves input order, and an empty input returns an empty vector.
- Checkers are cloneable; changing a cloned checker's allowlist does not change the original.

## Examples

Checking index and reference operations:

```rust
use strong_migrations::{Checker, Operation, Safety};

let checker = Checker::new();
let slow_index = Operation::AddIndex {
    table: "posts".to_string(),
    columns: vec!["title".to_string()],
    concurrently: false,
    algorithm: None,
};
let finding = checker.check(&slow_index);
assert_eq!(finding.safety, Safety::Dangerous);
assert_eq!(finding.safer_alternative, Some("build the index concurrently outside a transaction"));

let fast_index = Operation::AddIndex {
    table: "posts".to_string(),
    columns: vec!["title".to_string()],
    concurrently: false,
    algorithm: Some("CONCURRENTLY".to_string()),
};
assert_eq!(checker.check(&fast_index).safety, Safety::Safe);

let plain_reference = Operation::AddReference {
    table: "comments".to_string(),
    column: "post_id".to_string(),
    foreign_key: false,
};
assert_eq!(checker.check(&plain_reference).safety, Safety::Safe);
```

Allowlisting reviewed operations:

```rust
use strong_migrations::{Checker, Operation, Safety};

let mut checker = Checker::new();
let sql = Operation::Execute {
    sql: "UPDATE users SET admin = false".to_string(),
};
assert_eq!(checker.check(&sql).safety, Safety::Dangerous);
checker.allow_all(&["execute"]);
let finding = checker.check(&sql);
assert_eq!(finding.safety, Safety::Safe);
assert!(finding.allowlisted);
assert_eq!(finding.reason, "allowed by the caller's allowlist");
assert_eq!(finding.safer_alternative, None);
assert!(checker.is_safe(&sql));
```

## Errors and edge cases

- Classification never returns an error and never panics; every operation yields a `Finding`.
- Table, column and SQL strings are carried through in the finding and are not parsed or validated.
- `AddIndex` with `concurrently = true` is safe even if `algorithm` names another value; `AddReference` with `foreign_key = false` is safe without checking any nullable flag because the operation has no such field.
- `allow_all(&[])` changes nothing, duplicate allowlist entries are kept, and `Checker.allowlist` can be edited directly as a public field.
- An allowlisted safe operation still reports `allowlisted = true` and the allowlist reason.
- `Findings` are cloneable, and `Safety` is `Copy`.

## Divergences and limits

- This is a static checker only. It does not connect to a database, parse SQL, run Rails migrations or rewrite SQL automatically.
- The operation model is intentionally small; safety rules are fixed and there is no custom rule or configuration API beyond the allowlist.
- Reasons and alternatives are static strings tailored to the operation category, not specific table or column analysis.
- Zero runtime dependencies. MSRV 1.85.

## Tests

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

## License

MIT. See [LICENSE](LICENSE).
