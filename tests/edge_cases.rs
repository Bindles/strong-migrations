use strong_migrations::{Checker, Operation, Safety};

fn add_column(default: Option<&str>, nullable: bool) -> Operation {
    Operation::AddColumn {
        table: "users".to_string(),
        column: "bio".to_string(),
        default: default.map(str::to_string),
        nullable,
    }
}

fn add_index(concurrently: bool, algorithm: Option<&str>) -> Operation {
    Operation::AddIndex {
        table: "posts".to_string(),
        columns: vec!["title".to_string(), "body".to_string()],
        concurrently,
        algorithm: algorithm.map(str::to_string),
    }
}

fn remove_index(concurrently: bool) -> Operation {
    Operation::RemoveIndex {
        table: "posts".to_string(),
        columns: vec!["title".to_string()],
        concurrently,
    }
}

fn add_reference(foreign_key: bool) -> Operation {
    Operation::AddReference {
        table: "comments".to_string(),
        column: "post_id".to_string(),
        foreign_key,
    }
}

fn all_operations() -> Vec<Operation> {
    vec![
        add_column(None, true),
        add_column(None, false),
        add_column(Some("x"), true),
        add_column(Some("x"), false),
        Operation::RemoveColumn {
            table: "users".to_string(),
            column: "bio".to_string(),
        },
        Operation::RenameColumn {
            table: "users".to_string(),
            from: "bio".to_string(),
            to: "about".to_string(),
        },
        Operation::ChangeColumn {
            table: "users".to_string(),
            column: "bio".to_string(),
        },
        add_index(true, None),
        add_index(false, Some("CONCURRENTLY")),
        add_index(false, Some("Concurrently")),
        add_index(false, None),
        add_index(false, Some("btree")),
        remove_index(true),
        remove_index(false),
        add_reference(false),
        add_reference(true),
        Operation::Execute {
            sql: "SELECT 1".to_string(),
        },
    ]
}

#[test]
fn operation_names_match_allowlist_keys() {
    let cases = [
        (add_column(None, true), "add_column"),
        (
            Operation::RemoveColumn {
                table: String::new(),
                column: String::new(),
            },
            "remove_column",
        ),
        (
            Operation::RenameColumn {
                table: String::new(),
                from: String::new(),
                to: String::new(),
            },
            "rename_column",
        ),
        (
            Operation::ChangeColumn {
                table: String::new(),
                column: String::new(),
            },
            "change_column",
        ),
        (add_index(false, None), "add_index"),
        (remove_index(false), "remove_index"),
        (add_reference(false), "add_reference"),
        (Operation::Execute { sql: String::new() }, "execute"),
    ];
    for (operation, expected) in cases {
        assert_eq!(operation.name(), expected);
    }
}

#[test]
fn classifies_every_operation_variant() {
    let checker = Checker::new();
    let expected = [
        (Safety::Safe, None::<&str>),
        (
            Safety::Dangerous,
            Some("add the column as nullable, backfill, then add the constraint"),
        ),
        (
            Safety::Dangerous,
            Some("add the column without a default, then backfill in batches"),
        ),
        (
            Safety::Dangerous,
            Some("add the column without a default, then backfill in batches"),
        ),
        (
            Safety::Dangerous,
            Some("ignore the column in the application first, deploy, then remove it"),
        ),
        (
            Safety::Dangerous,
            Some("add the new column, write to both, backfill, then drop the old one"),
        ),
        (
            Safety::Dangerous,
            Some("add a new column, backfill, switch reads and writes, then remove the old one"),
        ),
        (Safety::Safe, None),
        (Safety::Safe, None),
        (Safety::Safe, None),
        (
            Safety::Dangerous,
            Some("build the index concurrently outside a transaction"),
        ),
        (
            Safety::Dangerous,
            Some("build the index concurrently outside a transaction"),
        ),
        (Safety::Safe, None),
        (
            Safety::Dangerous,
            Some("remove the index concurrently outside a transaction"),
        ),
        (Safety::Safe, None),
        (
            Safety::Dangerous,
            Some("add the column without a foreign key, then add the constraint later"),
        ),
        (
            Safety::Dangerous,
            Some("review the SQL and allowlist execute only when it is safe"),
        ),
    ];
    let operations = all_operations();
    assert_eq!(operations.len(), expected.len());
    for (operation, (safety, alternative)) in operations.iter().zip(expected) {
        let finding = checker.check(operation);
        assert_eq!(finding.operation, *operation);
        assert_eq!(finding.safety, safety, "operation: {operation:?}");
        assert_eq!(
            finding.safer_alternative, alternative,
            "operation: {operation:?}"
        );
        assert!(!finding.allowlisted);
        assert!(!finding.reason.is_empty());
        assert_eq!(checker.is_safe(operation), safety == Safety::Safe);
    }
}

#[test]
fn specific_safe_and_dangerous_reasons_are_stable() {
    let checker = Checker::new();
    let cases = [
        (
            add_column(None, true),
            "adding a nullable column without a default is safe",
        ),
        (
            Operation::RemoveColumn {
                table: String::new(),
                column: String::new(),
            },
            "removing a column breaks running code that still reads it",
        ),
        (
            Operation::RenameColumn {
                table: String::new(),
                from: String::new(),
                to: String::new(),
            },
            "renaming a column breaks running code during deploy",
        ),
        (
            Operation::ChangeColumn {
                table: String::new(),
                column: String::new(),
            },
            "changing a column type can lock the table",
        ),
        (add_index(true, None), "the index is built concurrently"),
        (remove_index(true), "the index is removed concurrently"),
        (
            add_reference(false),
            "adding a plain reference without a foreign key is safe",
        ),
        (
            Operation::Execute { sql: String::new() },
            "arbitrary SQL can lock tables or break running code",
        ),
    ];
    for (operation, reason) in cases {
        assert_eq!(checker.check(&operation).reason, reason);
    }
}

#[test]
fn allowlist_is_exact_case_sensitive_and_instance_local() {
    let sql = Operation::Execute {
        sql: "SELECT 1".to_string(),
    };
    let uppercase = Checker::new().allow("EXECUTE");
    assert!(!uppercase.is_safe(&sql));
    assert!(!uppercase.check(&sql).allowlisted);
    let allowed = Checker::new().allow("execute");
    assert!(allowed.check(&sql).allowlisted);
    let other = Checker::new().allow("remove_column");
    assert!(!other.check(&sql).allowlisted);
    assert!(!Checker::new().check(&sql).allowlisted);

    let mut shared = Checker::new();
    shared.allow_all(&["execute", "add_column"]);
    assert!(shared.is_safe(&sql));
    assert!(shared.is_safe(&add_column(Some("x"), false)));
    let cloned = shared.clone();
    assert_eq!(cloned, shared);
    shared.allowlist.push("add_reference".to_string());
    assert!(!cloned.is_safe(&add_reference(true)));
    assert!(shared.is_safe(&add_reference(true)));
}

#[test]
fn allowlisting_dangerous_operation_clears_reason_and_alternative() {
    let remove = Operation::RemoveColumn {
        table: "users".to_string(),
        column: "bio".to_string(),
    };
    let finding = Checker::new().allow("remove_column").check(&remove);
    assert_eq!(finding.safety, Safety::Safe);
    assert!(finding.allowlisted);
    assert_eq!(finding.reason, "allowed by the caller's allowlist");
    assert_eq!(finding.safer_alternative, None);
    assert_eq!(finding.operation, remove);
}

#[test]
fn allowlisting_safe_operation_marks_it_allowlisted_too() {
    let safe = add_column(None, true);
    let finding = Checker::new().allow("add_column").check(&safe);
    assert_eq!(finding.safety, Safety::Safe);
    assert!(finding.allowlisted);
    assert_eq!(finding.reason, "allowed by the caller's allowlist");
    assert_eq!(finding.safer_alternative, None);
}

#[test]
fn add_index_algorithm_requires_exact_concurrently_token() {
    let checker = Checker::new();
    assert_eq!(
        checker
            .check(&add_index(false, Some(" concurrently ")))
            .safety,
        Safety::Dangerous
    );
    assert_eq!(
        checker
            .check(&add_index(false, Some("CONCURRENTLY")))
            .safety,
        Safety::Safe
    );
    assert_eq!(
        checker.check(&add_index(false, Some("btree"))).safety,
        Safety::Dangerous
    );
    assert_eq!(
        checker.check(&add_index(true, Some("btree"))).safety,
        Safety::Safe
    );
    assert_eq!(
        checker.check(&add_index(false, None)).safety,
        Safety::Dangerous
    );
}

#[test]
fn check_all_preserves_order_and_reports_per_operation() {
    let checker = Checker::new().allow("execute");
    let operations = vec![
        Operation::Execute {
            sql: "VACUUM".to_string(),
        },
        add_column(None, true),
        remove_index(false),
    ];
    let findings = checker.check_all(&operations);
    assert_eq!(findings.len(), 3);
    assert!(findings[0].allowlisted);
    assert_eq!(findings[0].safety, Safety::Safe);
    assert!(!findings[1].allowlisted);
    assert_eq!(findings[1].safety, Safety::Safe);
    assert!(!findings[2].allowlisted);
    assert_eq!(findings[2].safety, Safety::Dangerous);
    assert_eq!(findings[0].operation, operations[0]);
    assert_eq!(findings[2].operation, operations[2]);
    assert!(checker.check_all(&[]).is_empty());
}

#[test]
fn allow_all_handles_empty_and_duplicate_names() {
    let mut checker = Checker::new();
    checker.allow_all(&[]);
    assert!(checker.allowlist.is_empty());
    checker.allow_all(&["execute", "execute"]);
    assert_eq!(
        checker.allowlist,
        vec!["execute".to_string(), "execute".to_string()]
    );
    let sql = Operation::Execute {
        sql: "SELECT 1".to_string(),
    };
    assert!(checker.check(&sql).allowlisted);
}

#[test]
fn findings_are_cloneable_and_safety_is_copy() {
    let finding = Checker::new().check(&add_column(None, true));
    let copied = finding.clone();
    assert_eq!(copied, finding);
    let safety = finding.safety;
    let again = safety;
    assert_eq!(safety, again);
    assert_eq!(safety, Safety::Safe);
    assert_ne!(Safety::Safe, Safety::Dangerous);
}

#[test]
fn builder_helpers_return_expected_checker_and_operations() {
    let checker = Checker::new().allow("execute").allow("remove_column");
    assert_eq!(
        checker.allowlist,
        vec!["execute".to_string(), "remove_column".to_string()]
    );
    let sql = Operation::Execute {
        sql: "UPDATE users SET admin = true".to_string(),
    };
    assert_eq!(checker.check(&sql).safety, Safety::Safe);
    assert_eq!(add_column(Some("0"), false).name(), "add_column");
    assert_eq!(add_index(false, None).name(), "add_index");
    assert_eq!(remove_index(false).name(), "remove_index");
    assert_eq!(add_reference(false).name(), "add_reference");
}
