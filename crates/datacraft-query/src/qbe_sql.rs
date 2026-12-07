//! QBE-to-SQL renderer (phase 150, step 150.4; item M179).
//!
//! A pure projection of the QBE model — source table, shown columns,
//! per-column criteria and sort — onto the source's SQL dialect. The
//! model stays the single source of truth: rendering never executes and
//! never imports SQL back into the grid. Identifiers are quoted through
//! the schema whitelist, criteria values come from the same typed parser
//! the engine uses, and a model the renderer cannot express answers
//! precisely instead of emitting wrong SQL.

use crate::qbe::{QueryDef, SortOrder};
use crate::query_criteria::{Predicate, parse_predicate};
use datacraft_types::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};

/// The SQL surface a rendered statement targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QbeSqlDialect {
    /// The driver's own engine (SQLite): stored value shapes as the file
    /// carries them (Currency scaled by 10⁴).
    Native,
    /// The materialized shadow engine (Jet/ACE/CSV): SQLite semantics over
    /// the port rows (Currency unscaled REAL).
    Shadow,
}

impl QbeSqlDialect {
    /// The label the query window shows.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Native => "SQLite (native)",
            Self::Shadow => "shadow SQL",
        }
    }
}

/// Renders `def` against `source` for the given dialect.
pub fn render(def: &QueryDef, source: &TableDef, dialect: QbeSqlDialect) -> Result<String, String> {
    let shown: Vec<&str> = def
        .fields
        .iter()
        .filter(|field| field.shown)
        .map(|field| field.name.as_str())
        .collect();
    if shown.is_empty() {
        return Err("the query shows no columns — mark a field as shown first".to_owned());
    }
    let mut projection = Vec::with_capacity(shown.len());
    for name in shown {
        projection.push(quote(&column(source, name)?.name));
    }
    let mut sql = format!(
        "SELECT {} FROM {}",
        projection.join(", "),
        quote(&source.name)
    );

    // Criteria: OR within a column, AND across columns (the engine rule).
    let mut groups: Vec<String> = Vec::new();
    for field in &def.fields {
        if field.criteria.is_empty() {
            continue;
        }
        let column = column(source, &field.name)?;
        let mut ors = Vec::with_capacity(field.criteria.len());
        for criteria in &field.criteria {
            let predicate = parse_predicate(criteria, &field.name, column)
                .map_err(|error| error.to_string())?;
            ors.push(predicate_sql(column, &predicate, dialect)?);
        }
        // Every column group stays parenthesized: one OR group is still a
        // unit beside the AND chain, and the text mirrors the model.
        groups.push(format!("({})", ors.join(" OR ")));
    }
    if !groups.is_empty() {
        sql.push_str(&format!(" WHERE {}", groups.join(" AND ")));
    }

    // Sort: grid order, leftmost first (the engine's stable rule).
    let mut orders = Vec::new();
    for field in &def.fields {
        let direction = match field.sort {
            SortOrder::None => continue,
            SortOrder::Ascending => "ASC",
            SortOrder::Descending => "DESC",
        };
        let column = column(source, &field.name)?;
        orders.push(format!("{} {direction}", quote(&column.name)));
    }
    if !orders.is_empty() {
        sql.push_str(&format!(" ORDER BY {}", orders.join(", ")));
    }
    Ok(sql)
}

/// The source field behind a grid column (the schema whitelist).
fn column<'a>(source: &'a TableDef, name: &str) -> Result<&'a FieldDef, String> {
    source
        .fields
        .iter()
        .find(|field| field.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("field {name:?} is not a field of {:?}", source.name))
}

/// One typed predicate as SQL.
fn predicate_sql(
    column: &FieldDef,
    predicate: &Predicate,
    dialect: QbeSqlDialect,
) -> Result<String, String> {
    let lhs = quote(&column.name);
    if let Predicate::Like(pattern) = predicate {
        return Ok(format!("{lhs} LIKE {} ESCAPE '\\'", like_literal(pattern)?));
    }
    let (operator, value) = match predicate {
        Predicate::Equal(value) => ("=", value),
        Predicate::NotEqual(value) => ("<>", value),
        Predicate::Less(value) => ("<", value),
        Predicate::LessEqual(value) => ("<=", value),
        Predicate::Greater(value) => (">", value),
        Predicate::GreaterEqual(value) => (">=", value),
        Predicate::Like(_) => unreachable!("handled above"),
    };
    Ok(format!(
        "{lhs} {operator} {}",
        literal(value, &column.kind, dialect)?
    ))
}

/// Access wildcards (`*`, `?`) as a SQL LIKE pattern with an explicit
/// escape character. `#` digit wildcards and character classes have no
/// exact SQL LIKE equivalent and refuse.
fn like_literal(pattern: &str) -> Result<String, String> {
    if pattern.contains(['[', ']', '#', '!']) {
        return Err(format!(
            "the Access pattern {pattern:?} uses a character class or the `#` digit wildcard — \
             SQL LIKE cannot express it exactly"
        ));
    }
    let mut mapped = String::with_capacity(pattern.len());
    for character in pattern.chars() {
        match character {
            '*' => mapped.push('%'),
            '?' => mapped.push('_'),
            '%' | '_' | '\\' => {
                mapped.push('\\');
                mapped.push(character);
            }
            other => mapped.push(other),
        }
    }
    Ok(format!("'{}'", mapped.replace('\'', "''")))
}

/// One typed value as a dialect-correct SQL literal.
fn literal(value: &FieldValue, kind: &FieldKind, dialect: QbeSqlDialect) -> Result<String, String> {
    Ok(match value {
        FieldValue::Null => "NULL".to_owned(),
        FieldValue::Boolean(flag) => u8::from(*flag).to_string(),
        FieldValue::Integer(number) => number.to_string(),
        FieldValue::Float(number) => real(*number)?,
        // Native storage keeps the scaled marker; the shadow engine
        // materializes Currency unscaled (M36 fence).
        FieldValue::Currency(scaled) => match dialect {
            QbeSqlDialect::Native => scaled.to_string(),
            QbeSqlDialect::Shadow => real(*scaled as f64 / 10_000.0)?,
        },
        FieldValue::DateTime(days) => real(*days)?,
        FieldValue::Decimal(scaled) => match decimal_scale(kind) {
            0 => scaled.to_string(),
            scale => real(*scaled as f64 / 10f64.powi(scale as i32))?,
        },
        FieldValue::Text(text) => format!("'{}'", text.replace('\'', "''")),
        FieldValue::Binary(_) | FieldValue::Guid(_) | FieldValue::Complex(_) => {
            return Err(format!(
                "a {} criteria value cannot be rendered as a SQL literal",
                datacraft_types::field_kind_display(kind)
            ));
        }
    })
}

fn decimal_scale(kind: &FieldKind) -> u32 {
    match kind {
        FieldKind::Number(NumericKind::Decimal { scale, .. }) => u32::from(*scale),
        _ => 0,
    }
}

/// Finite reals only; an infinity or NaN refuses instead of emitting
/// non-portable SQL.
fn real(number: f64) -> Result<String, String> {
    if number.is_finite() {
        Ok(number.to_string())
    } else {
        Err("a non-finite criteria value cannot be rendered as SQL".to_owned())
    }
}

/// SQL identifier quoting (`"` doubled).
fn quote(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_and_text_escape_their_quotes() {
        assert_eq!(quote("a\"b"), "\"a\"\"b\"");
        assert_eq!(
            literal(
                &FieldValue::Text("it's".into()),
                &FieldKind::Memo,
                QbeSqlDialect::Native
            )
            .expect("text"),
            "'it''s'"
        );
    }

    #[test]
    fn like_maps_access_wildcards_and_escapes_sql_ones() {
        assert_eq!(like_literal("a*?%_").expect("pattern"), "'a%_\\%\\_'");
        assert!(like_literal("[a-z]").is_err());
        assert!(like_literal("#12").is_err());
    }
}
