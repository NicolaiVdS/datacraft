//! Field and value helpers of the template registry (phase 150, L30 split).

use crate::schema::{AutoKind, FieldDef, FieldKind, FieldValue};

pub(super) fn text(name: &str, max_len: u16) -> FieldDef {
    FieldDef::new(name, FieldKind::Text { max_len })
}

pub(super) fn required(mut field: FieldDef) -> FieldDef {
    field.properties.required = true;
    field
}

pub(super) fn autonumber(name: &str) -> FieldDef {
    FieldDef::new(name, FieldKind::AutoNumber(AutoKind::LongInteger))
}

pub(super) fn nul() -> FieldValue {
    FieldValue::Null
}

pub(super) fn text_value(value: &str) -> FieldValue {
    FieldValue::Text(value.to_owned())
}

pub(super) fn int(value: i64) -> FieldValue {
    FieldValue::Integer(value)
}

/// Currency in its storage scale (10⁻⁴): `money(45_900_000)` = 4590.00.
pub(super) fn money(value: i64) -> FieldValue {
    FieldValue::Currency(value)
}

pub(super) fn yes() -> FieldValue {
    FieldValue::Boolean(true)
}

pub(super) fn no() -> FieldValue {
    FieldValue::Boolean(false)
}

pub(super) fn date(ole_days: f64) -> FieldValue {
    FieldValue::DateTime(ole_days)
}
