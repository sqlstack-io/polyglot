//! In strict validation, where a relation listed without columns has unknown columns, an
//! unqualified GROUP BY key that only a source with unknown columns can hold groups that
//! source's column.

use polyglot_sql::{validate_with_schema, DialectType, SchemaValidationOptions, ValidationSchema};

fn schema() -> ValidationSchema {
    serde_json::from_value(serde_json::json!({
        "tables": [
            {"name": "orders", "columns": [
                {"name": "id", "type": "INT"},
                {"name": "customer_id", "type": "INT"}
            ]},
            {"name": "customers", "columns": [
                {"name": "id", "type": "INT"},
                {"name": "customer_id", "type": "INT"}
            ]},
            {"name": "shipments", "columns": []},
            {"name": "returns", "columns": []}
        ],
        "strict": true
    }))
    .unwrap()
}

fn options() -> SchemaValidationOptions {
    SchemaValidationOptions {
        semantic: true,
        check_types: true,
        check_references: true,
        strict: Some(true),
        ..Default::default()
    }
}

/// Every finding, warnings included, as a host that refuses on any finding sees them.
fn errors(sql: &str, dialect: DialectType) -> Vec<String> {
    validate_with_schema(sql, dialect, &schema(), &options())
        .errors
        .into_iter()
        .map(|error| format!("{}: {}", error.code, error.message))
        .collect()
}

#[test]
fn an_unqualified_group_by_key_only_an_unknown_source_can_hold_groups_its_column() {
    let accepted = [
        "SELECT CAST(s.carrier_code AS STRING), count(*) FROM shipments s \
         JOIN customers c ON s.customer_id = c.customer_id GROUP BY carrier_code",
        "SELECT s.carrier_code, count(*) FROM shipments s \
         JOIN returns r ON s.customer_id = r.customer_id GROUP BY carrier_code",
        "SELECT carrier_code, count(*) FROM shipments s \
         JOIN customers c ON s.customer_id = c.customer_id GROUP BY s.carrier_code",
        "SELECT carrier_code, count(*) FROM shipments s \
         JOIN returns r ON TRUE GROUP BY s.carrier_code",
    ];
    let refused = [
        "SELECT o.id, count(*) FROM orders o JOIN customers c ON o.id = c.customer_id GROUP BY id",
        "SELECT s.carrier_code, count(*) FROM shipments s GROUP BY customer_id",
        "SELECT (SELECT carrier_code FROM shipments s JOIN returns r ON TRUE \
         GROUP BY x.carrier_code) FROM shipments x",
    ];
    let claimed = [
        "SELECT s.carrier_code, r.carrier_code, count(*) FROM shipments s \
         JOIN returns r ON TRUE GROUP BY carrier_code",
        "SELECT r.carrier_code, s.carrier_code, count(*) FROM shipments s \
         JOIN returns r ON TRUE GROUP BY carrier_code",
    ];
    let ungrouped = |sql: &str, dialect| {
        errors(sql, dialect)
            .iter()
            .filter(|error| error.starts_with("E230"))
            .count()
    };
    for dialect in [DialectType::Databricks, DialectType::DuckDB] {
        for sql in accepted {
            assert_eq!(
                errors(sql, dialect),
                Vec::<String>::new(),
                "{dialect:?} {sql}"
            );
        }
        for sql in refused {
            assert!(ungrouped(sql, dialect) > 0, "{dialect:?} {sql}");
        }
        for sql in claimed {
            assert_eq!(ungrouped(sql, dialect), 1, "{dialect:?} {sql}");
        }
    }
}
