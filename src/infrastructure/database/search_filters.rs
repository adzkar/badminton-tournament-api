use sea_orm::sea_query::extension::postgres::PgExpr;
use sea_orm::sea_query::{Expr, IntoColumnRef, SimpleExpr};

/// Escape the characters that are significant in PostgreSQL `LIKE` patterns.
///
/// PostgreSQL uses backslash as the default `LIKE` escape character. Values are still
/// bound separately from the SQL statement; this escaping only controls wildcard semantics.
pub fn escape_like_pattern(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        if matches!(character, '\\' | '%' | '_') {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

/// Build a substring pattern while treating every user-supplied wildcard literally.
pub fn contains_pattern(value: &str) -> String {
    format!("%{}%", escape_like_pattern(value))
}

/// Build a parameterized PostgreSQL case-insensitive substring match for a text column.
pub fn ilike_contains<C>(column: C, search: &str) -> SimpleExpr
where
    C: IntoColumnRef,
{
    Expr::col(column).ilike(contains_pattern(search))
}

/// Build a parameterized PostgreSQL case-sensitive substring match for a text column.
pub fn like_contains<C>(column: C, search: &str) -> SimpleExpr
where
    C: IntoColumnRef,
{
    Expr::col(column).like(contains_pattern(search))
}

#[cfg(test)]
mod tests {
    use sea_orm::sea_query::{PostgresQueryBuilder, Query};

    use super::*;
    use crate::infrastructure::database::entities::players;

    fn build_query(search: &str, case_insensitive: bool) -> (String, sea_orm::sea_query::Values) {
        let expression = if case_insensitive {
            ilike_contains((players::Entity, players::Column::Name), search)
        } else {
            like_contains((players::Entity, players::Column::Name), search)
        };
        let query = Query::select()
            .column(players::Column::Name)
            .from(players::Entity)
            .and_where(expression)
            .to_owned();
        query.build(PostgresQueryBuilder)
    }

    #[test]
    fn wildcard_characters_are_escaped() {
        assert_eq!(escape_like_pattern(r"\%_"), r"\\\%\_");
        assert_eq!(contains_pattern("plain"), "%plain%");
    }

    #[test]
    fn malicious_input_is_bound_not_embedded_in_sql() {
        let payload = "'; DROP TABLE rounds; --";
        let (sql, values) = build_query(payload, true);

        assert!(sql.contains("ILIKE $1"), "unexpected SQL: {sql}");
        assert!(
            sql.contains("\"players\".\"name\""),
            "search column should be table-qualified: {sql}"
        );
        assert!(
            !sql.contains("DROP TABLE"),
            "payload embedded in SQL: {sql}"
        );

        let bound_pattern: String = values
            .0
            .into_iter()
            .next()
            .expect("search pattern should be bound")
            .unwrap();
        assert_eq!(bound_pattern, format!("%{payload}%"));
    }

    #[test]
    fn sql_injection_boolean_payload_is_bound_not_embedded_in_sql() {
        let payload = "' OR '1'='1";
        let (sql, values) = build_query(payload, true);

        assert!(!sql.contains("'1'"), "payload embedded in SQL: {sql}");
        let bound_pattern: String = values
            .0
            .into_iter()
            .next()
            .expect("search pattern should be bound")
            .unwrap();
        assert_eq!(bound_pattern, format!("%{payload}%"));
    }

    #[test]
    fn case_sensitive_helper_uses_like() {
        let (sql, _) = build_query("Player", false);

        assert!(sql.contains(" LIKE $1"), "unexpected SQL: {sql}");
        assert!(!sql.contains("ILIKE"), "unexpected SQL: {sql}");
    }
}
