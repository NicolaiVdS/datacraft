//! Domain value type (step 3.1, item H10).
//!
//! `FieldValue` is the runtime counterpart of storage's physical
//! `StorageValue`: the command bus (Phase 4) and the schema validator speak
//! this type, storage maps its parsed values onto it at the engine boundary.

use serde::{Deserialize, Serialize};

/// One sub-record of a complex value (an attachment row, a multi-value
/// element or a version-history entry, step 16.1 / M4).
///
/// The flat backing table's internal link column (`_<name>`) and its
/// AutoNumber identity column are not part of the record — they are the
/// decoder's grouping keys, not user-visible data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComplexRecord {
    /// Sub-record fields in flat-table order.
    pub fields: Vec<ComplexField>,
}

/// One named field of a complex sub-record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComplexField {
    /// Field name as stored in the flat table.
    pub name: String,
    /// Field value.
    pub value: FieldValue,
}

impl ComplexRecord {
    /// Looks up a field by exact name.
    pub fn field(&self, name: &str) -> Option<&FieldValue> {
        self.fields
            .iter()
            .find(|field| field.name == name)
            .map(|field| &field.value)
    }

    /// The scalar used for display and QBE EXISTS predicates: `Value` for
    /// multi-value rows, `FileName` for attachment rows, otherwise the first
    /// non-binary field. `None` when the record has no scalar-shaped field.
    pub fn scalar(&self) -> Option<&FieldValue> {
        for preferred in ["Value", "FileName"] {
            if let Some(value) = self.field(preferred) {
                return Some(value);
            }
        }
        self.fields
            .iter()
            .find(|field| !matches!(field.value, FieldValue::Binary(_)))
            .map(|field| &field.value)
    }
}

/// A domain value of any field family; `Null` is a distinct value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FieldValue {
    /// SQL NULL.
    Null,
    /// Yes/No value.
    Boolean(bool),
    /// Integral value (Byte/Integer/Long Integer, widened).
    Integer(i64),
    /// Floating-point value (Single/Double).
    Float(f64),
    /// Currency in scaled integer form (factor 10⁻⁴).
    Currency(i64),
    /// Date/time in OLE Automation form (days since 1899-12-30).
    DateTime(f64),
    /// Fixed-point decimal in scaled integer form (scale from the field).
    Decimal(i128),
    /// Text value.
    Text(String),
    /// Raw binary value.
    Binary(Vec<u8>),
    /// 16-byte replication identifier.
    Guid([u8; 16]),
    /// ACE complex cell: the ordered sub-records of the backing table
    /// (attachments, multi-value elements or version-history entries).
    Complex(Vec<ComplexRecord>),
}

impl FieldValue {
    /// Value family name used in kind-mismatch diagnostics (mirrors
    /// [`FieldKind::family`](crate::FieldKind::family)).
    pub fn family(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Boolean(_) => "boolean",
            Self::Integer(_) => "integer",
            Self::Float(_) => "float",
            Self::Currency(_) => "currency",
            Self::DateTime(_) => "date/time",
            Self::Decimal(_) => "decimal",
            Self::Text(_) => "text",
            Self::Binary(_) => "binary",
            Self::Guid(_) => "guid",
            Self::Complex(_) => "complex",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every variant reports its family name — mismatch diagnostics name
    /// both sides, so all families must be stable.
    #[test]
    fn family_names_cover_every_variant() {
        let cases: [(FieldValue, &str); 11] = [
            (FieldValue::Null, "null"),
            (FieldValue::Boolean(true), "boolean"),
            (FieldValue::Integer(1), "integer"),
            (FieldValue::Float(1.0), "float"),
            (FieldValue::Currency(1), "currency"),
            (FieldValue::DateTime(1.0), "date/time"),
            (FieldValue::Decimal(1), "decimal"),
            (FieldValue::Text("t".into()), "text"),
            (FieldValue::Binary(vec![]), "binary"),
            (FieldValue::Guid([0; 16]), "guid"),
            (FieldValue::Complex(vec![]), "complex"),
        ];
        for (value, family) in cases {
            assert_eq!(value.family(), family, "family of {value:?}");
        }
    }
}

/// Parses decimal text onto a scale-scaled integer (phase 105, step
/// 105.1; item M138 — moved verbatim from the datasheet's row editor so
/// the criteria parser and the edit path share one rule): a dotted form
/// pads to `scale` fractional digits, an all-integer text is the scaled
/// value itself. The error messages are part of the rule — the editor
/// surfaces them verbatim.
pub fn parse_scaled_decimal(text: &str, scale: u8) -> Result<i128, String> {
    let trimmed = text.trim();
    let (negative, unsigned) = match trimmed.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, trimmed.strip_prefix('+').unwrap_or(trimmed)),
    };
    let (int_part, frac_part) = match unsigned.split_once('.') {
        Some((int_part, frac_part)) => (int_part, frac_part),
        None => (unsigned, ""),
    };
    if (int_part.is_empty() && frac_part.is_empty())
        || !int_part.chars().all(|c| c.is_ascii_digit())
        || !frac_part.chars().all(|c| c.is_ascii_digit())
    {
        return Err(format!("expected a number, found {text:?}"));
    }
    if frac_part.len() > usize::from(scale) {
        return Err(format!(
            "at most {scale} decimal places, found {}",
            frac_part.len()
        ));
    }
    let malformed = || format!("expected a number, found {text:?}");
    let integer: i128 = if int_part.is_empty() {
        0
    } else {
        int_part.parse().map_err(|_| malformed())?
    };
    let padded = format!(
        "{frac_part}{}",
        "0".repeat(usize::from(scale) - frac_part.len())
    );
    let fraction: i128 = if padded.is_empty() {
        0
    } else {
        padded.parse().map_err(|_| malformed())?
    };
    let factor = 10i128
        .checked_pow(u32::from(scale))
        .ok_or_else(|| format!("value is out of range: {text:?}"))?;
    let magnitude = integer
        .checked_mul(factor)
        .and_then(|value| value.checked_add(fraction))
        .ok_or_else(|| format!("value is out of range: {text:?}"))?;
    Ok(if negative { -magnitude } else { magnitude })
}

#[cfg(test)]
mod scaled_tests {
    use super::*;

    #[test]
    fn the_dotted_form_pads_to_the_declared_scale() {
        assert_eq!(parse_scaled_decimal("25.50", 2), Ok(2_550));
        assert_eq!(parse_scaled_decimal("-0.05", 2), Ok(-5));
        assert_eq!(parse_scaled_decimal(".5", 4), Ok(5_000));
        assert_eq!(parse_scaled_decimal("0.2550", 4), Ok(2_550));
        // A bare integer is the plain value (the editor's rule) — the
        // criteria parser therefore tries its historical raw-scaled
        // form first and only falls back here for dotted input.
        assert_eq!(parse_scaled_decimal("2550", 2), Ok(255_000));
        assert!(parse_scaled_decimal("0.125", 2).is_err());
        assert!(parse_scaled_decimal("x", 2).is_err());
    }
}
