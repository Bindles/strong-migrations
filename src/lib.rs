#![forbid(unsafe_code)]
#![warn(missing_docs)]
//! Migration safety checker shaped like the strong_migrations gem.
//!
//! ```
//! use strong_migrations::{Checker, Operation, Safety};
//!
//! let checker = Checker::new();
//! let safe = checker.check(&Operation::AddColumn {
//!     table: "users".to_string(),
//!     column: "bio".to_string(),
//!     default: None,
//!     nullable: true,
//! });
//! assert_eq!(safe.safety, Safety::Safe);
//! let dangerous = checker.check(&Operation::RemoveColumn {
//!     table: "users".to_string(),
//!     column: "bio".to_string(),
//! });
//! assert_eq!(dangerous.safety, Safety::Dangerous);
//! assert!(dangerous.safer_alternative.is_some());
//! ```

/// One migration operation to check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    /// Add a column to a table.
    AddColumn {
        /// Target table name.
        table: String,
        /// Column to add.
        column: String,
        /// Optional default value or expression for the new column.
        default: Option<String>,
        /// Whether the new column accepts NULL values.
        nullable: bool,
    },
    /// Remove a column from a table.
    RemoveColumn {
        /// Target table name.
        table: String,
        /// Column to remove.
        column: String,
    },
    /// Rename a column in a table.
    RenameColumn {
        /// Target table name.
        table: String,
        /// Existing column name.
        from: String,
        /// New column name.
        to: String,
    },
    /// Change a column's type or definition.
    ChangeColumn {
        /// Target table name.
        table: String,
        /// Column to change.
        column: String,
    },
    /// Create an index on one or more columns.
    AddIndex {
        /// Target table name.
        table: String,
        /// Columns in the index.
        columns: Vec<String>,
        /// Whether the index is built concurrently.
        concurrently: bool,
        /// Optional algorithm name; `concurrently` also counts as safe.
        algorithm: Option<String>,
    },
    /// Drop an index from a table.
    RemoveIndex {
        /// Target table name.
        table: String,
        /// Columns in the index.
        columns: Vec<String>,
        /// Whether the index is dropped concurrently.
        concurrently: bool,
    },
    /// Add a reference column to a table.
    AddReference {
        /// Target table name.
        table: String,
        /// Reference column name.
        column: String,
        /// Whether a foreign-key constraint is added with the column.
        foreign_key: bool,
    },
    /// Run arbitrary SQL.
    Execute {
        /// SQL text to check.
        sql: String,
    },
}

impl Operation {
    /// The name used by [`Checker::allow`].
    pub fn name(&self) -> &'static str {
        match self {
            Self::AddColumn { .. } => "add_column",
            Self::RemoveColumn { .. } => "remove_column",
            Self::RenameColumn { .. } => "rename_column",
            Self::ChangeColumn { .. } => "change_column",
            Self::AddIndex { .. } => "add_index",
            Self::RemoveIndex { .. } => "remove_index",
            Self::AddReference { .. } => "add_reference",
            Self::Execute { .. } => "execute",
        }
    }
}

/// Safety level for one operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Safety {
    /// The operation is safe to run as given, or its name is allowlisted.
    Safe,
    /// The operation can lock tables or break running code.
    Dangerous,
}

/// Result of checking one operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The checked operation.
    pub operation: Operation,
    /// Safety classification for the operation.
    pub safety: Safety,
    /// Short static explanation of the classification.
    pub reason: &'static str,
    /// Suggested safer migration path for a dangerous operation.
    pub safer_alternative: Option<&'static str>,
    /// Whether the operation name matched the checker allowlist.
    pub allowlisted: bool,
}

/// Checker with an allowlist of operation names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Checker {
    /// Operation names that bypass the danger checks when listed here.
    pub allowlist: Vec<String>,
}

impl Checker {
    /// Create a checker with an empty allowlist.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add one operation name to the allowlist and return the checker.
    pub fn allow(mut self, operation: &str) -> Self {
        self.allowlist.push(operation.to_string());
        self
    }

    /// Add several operation names to the allowlist.
    pub fn allow_all(&mut self, operations: &[&str]) {
        self.allowlist
            .extend(operations.iter().map(|name| (*name).to_string()));
    }

    /// Check one operation and return its finding.
    pub fn check(&self, operation: &Operation) -> Finding {
        if self.allowlist.iter().any(|name| name == operation.name()) {
            return Finding {
                operation: operation.clone(),
                safety: Safety::Safe,
                reason: "allowed by the caller's allowlist",
                safer_alternative: None,
                allowlisted: true,
            };
        }
        let (safety, reason, safer_alternative) = match operation {
            Operation::AddColumn {
                default, nullable, ..
            } => {
                if default.is_some() {
                    (
                        Safety::Dangerous,
                        "adding a column with a default can lock the table for a rewrite",
                        Some("add the column without a default, then backfill in batches"),
                    )
                } else if !nullable {
                    (
                        Safety::Dangerous,
                        "adding a NOT NULL column without a default fails on existing rows",
                        Some("add the column as nullable, backfill, then add the constraint"),
                    )
                } else {
                    (
                        Safety::Safe,
                        "adding a nullable column without a default is safe",
                        None,
                    )
                }
            }
            Operation::RemoveColumn { .. } => (
                Safety::Dangerous,
                "removing a column breaks running code that still reads it",
                Some("ignore the column in the application first, deploy, then remove it"),
            ),
            Operation::RenameColumn { .. } => (
                Safety::Dangerous,
                "renaming a column breaks running code during deploy",
                Some("add the new column, write to both, backfill, then drop the old one"),
            ),
            Operation::ChangeColumn { .. } => (
                Safety::Dangerous,
                "changing a column type can lock the table",
                Some(
                    "add a new column, backfill, switch reads and writes, then remove the old one",
                ),
            ),
            Operation::AddIndex {
                concurrently,
                algorithm,
                ..
            } => {
                let safe_concurrently = *concurrently
                    || algorithm
                        .as_deref()
                        .is_some_and(|name| name.eq_ignore_ascii_case("concurrently"));
                if safe_concurrently {
                    (Safety::Safe, "the index is built concurrently", None)
                } else {
                    (
                        Safety::Dangerous,
                        "adding an index without concurrently locks writes",
                        Some("build the index concurrently outside a transaction"),
                    )
                }
            }
            Operation::RemoveIndex { concurrently, .. } => {
                if *concurrently {
                    (Safety::Safe, "the index is removed concurrently", None)
                } else {
                    (
                        Safety::Dangerous,
                        "removing an index without concurrently locks writes",
                        Some("remove the index concurrently outside a transaction"),
                    )
                }
            }
            Operation::AddReference { foreign_key, .. } => {
                if *foreign_key {
                    (
                        Safety::Dangerous,
                        "adding a foreign key validates all rows and locks writes",
                        Some("add the column without a foreign key, then add the constraint later"),
                    )
                } else {
                    (
                        Safety::Safe,
                        "adding a plain reference without a foreign key is safe",
                        None,
                    )
                }
            }
            Operation::Execute { .. } => (
                Safety::Dangerous,
                "arbitrary SQL can lock tables or break running code",
                Some("review the SQL and allowlist execute only when it is safe"),
            ),
        };
        Finding {
            operation: operation.clone(),
            safety,
            reason,
            safer_alternative,
            allowlisted: false,
        }
    }

    /// Check operations in order and return one finding for each.
    pub fn check_all(&self, operations: &[Operation]) -> Vec<Finding> {
        operations
            .iter()
            .map(|operation| self.check(operation))
            .collect()
    }

    /// Return true when checking the operation reports [`Safety::Safe`].
    pub fn is_safe(&self, operation: &Operation) -> bool {
        self.check(operation).safety == Safety::Safe
    }
}
