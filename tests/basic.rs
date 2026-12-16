use strong_migrations::{Checker, Operation, Safety};

fn add_column(default: Option<&str>, nullable: bool) -> Operation {
    Operation::AddColumn {
        table: "users".to_string(),
        column: "bio".to_string(),
        default: default.map(str::to_string),
        nullable,
    }
}

#[test]
fn classifies_column_changes() {
    let checker = Checker::new();
    let safe = checker.check(&add_column(None, true));
    assert_eq!(safe.safety, Safety::Safe);
    assert_eq!(safe.safer_alternative, None);
    let with_default = checker.check(&add_column(Some("x"), true));
    assert_eq!(with_default.safety, Safety::Dangerous);
    assert!(with_default.safer_alternative.is_some());
    let not_null = checker.check(&add_column(None, false));
    assert_eq!(not_null.safety, Safety::Dangerous);
    assert!(checker.check(&add_column(Some("x"), false)).safety == Safety::Dangerous);
    for operation in [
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
    ] {
        let finding = checker.check(&operation);
        assert_eq!(finding.safety, Safety::Dangerous);
        assert!(finding.safer_alternative.is_some());
        assert!(!finding.allowlisted);
    }
}

#[test]
fn classifies_indexes_references_and_sql() {
    let checker = Checker::new();
    let index = Operation::AddIndex {
        table: "posts".to_string(),
        columns: vec!["title".to_string()],
        concurrently: false,
        algorithm: None,
    };
    assert_eq!(checker.check(&index).safety, Safety::Dangerous);
    let concurrent = Operation::AddIndex {
        table: "posts".to_string(),
        columns: vec!["title".to_string()],
        concurrently: false,
        algorithm: Some("CONCURRENTLY".to_string()),
    };
    assert_eq!(checker.check(&concurrent).safety, Safety::Safe);
    let remove = Operation::RemoveIndex {
        table: "posts".to_string(),
        columns: vec!["title".to_string()],
        concurrently: false,
    };
    assert_eq!(checker.check(&remove).safety, Safety::Dangerous);
    let remove_fast = Operation::RemoveIndex {
        table: "posts".to_string(),
        columns: vec!["title".to_string()],
        concurrently: true,
    };
    assert_eq!(checker.check(&remove_fast).safety, Safety::Safe);
    let reference = Operation::AddReference {
        table: "comments".to_string(),
        column: "post_id".to_string(),
        foreign_key: true,
    };
    assert_eq!(checker.check(&reference).safety, Safety::Dangerous);
    let plain = Operation::AddReference {
        table: "comments".to_string(),
        column: "post_id".to_string(),
        foreign_key: false,
    };
    assert_eq!(checker.check(&plain).safety, Safety::Safe);
    let sql = Operation::Execute {
        sql: "UPDATE users SET admin = false".to_string(),
    };
    assert_eq!(checker.check(&sql).safety, Safety::Dangerous);
}

#[test]
fn allowlist_marks_operations_safe() {
    let mut checker = Checker::new();
    let sql = Operation::Execute {
        sql: "SELECT 1".to_string(),
    };
    assert!(!checker.is_safe(&sql));
    checker.allow_all(&["execute"]);
    let finding = checker.check(&sql);
    assert_eq!(finding.safety, Safety::Safe);
    assert!(finding.allowlisted);
    assert_eq!(finding.reason, "allowed by the caller's allowlist");
    assert!(checker.is_safe(&sql));
    let checker = Checker::new().allow("remove_column");
    let remove = Operation::RemoveColumn {
        table: "users".to_string(),
        column: "bio".to_string(),
    };
    assert!(checker.check(&remove).allowlisted);
    let findings = checker.check_all(&[remove, add_column(None, true)]);
    assert_eq!(findings.len(), 2);
    assert!(findings[0].allowlisted);
    assert!(!findings[1].allowlisted);
    assert_eq!(
        Operation::AddColumn {
            table: String::new(),
            column: String::new(),
            default: None,
            nullable: true,
        }
        .name(),
        "add_column"
    );
}
