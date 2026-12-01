//! Coercion edge paths through the expression service's public seam
//! (step 15.1, item H41; phase 24 coverage gate). The crate-internal
//! `coerce::tests` unit suite pins the functions directly; this file
//! drives the same coercion rules the way a caller sees them —
//! `Expression::evaluate`, `field_ord` and `numeric_view` — for the
//! arithmetic arms and the cross-family ordering the unit suite does not
//! reach: the generic float division, integer subtraction, the NULL
//! propagation of `\`/`Mod`, decimal-plus-integer arithmetic and a
//! currency compared against a boolean.

use datacraft_expr::{Expression, Scope, field_ord};
use datacraft_types::FieldValue;

fn eval(
    source: &str,
    values: &[(&str, FieldValue)],
) -> Result<FieldValue, datacraft_expr::ExprError> {
    let mut scope = Scope::new();
    for (name, value) in values {
        scope.set(*name, value.clone());
    }
    Expression::evaluate(
        &datacraft_expr::parse(source).expect("the source parses"),
        &scope,
    )
}

/// `/` widens unlike families to a float: a float dividend over an
/// integer divisor keeps full precision instead of truncating.
#[test]
fn float_division_widens_to_a_float() {
    assert_eq!(
        eval("5.0 / 2", &[]),
        Ok(FieldValue::Float(2.5)),
        "the generic float arm carries the division"
    );
    assert_eq!(
        eval("7 / 2", &[]),
        Ok(FieldValue::Float(3.5)),
        "integer operands divide as a float, not an integer"
    );
}

/// Integer subtraction and multiplication keep the integer family and
/// its overflow guard.
#[test]
fn integer_subtraction_stays_integer() {
    assert_eq!(eval("7 - 2", &[]), Ok(FieldValue::Integer(5)));
    assert_eq!(eval("2 - 7", &[]), Ok(FieldValue::Integer(-5)));
    assert_eq!(eval("7 * 3", &[]), Ok(FieldValue::Integer(21)));
}

/// `\` and `Mod` propagate NULL before rounding their operands.
#[test]
fn integer_arithmetic_propagates_null() {
    assert_eq!(eval("Null \\ 2", &[]), Ok(FieldValue::Null));
    assert_eq!(eval("2 Mod Null", &[]), Ok(FieldValue::Null));
}

/// A decimal paired with an integer stays decimal: the raw scaled
/// integers are added, not the widened floats.
#[test]
fn decimal_plus_integer_adds_the_scaled_integers() {
    assert_eq!(
        eval("[Amount] + 1", &[("Amount", FieldValue::Decimal(2_550))]),
        Ok(FieldValue::Decimal(2_551))
    );
}

/// Currency arithmetic stays on its scale: two currency operands add,
/// subtract and divide as scaled integers, and a float operand widens the
/// pair through the currency's own float view.
#[test]
fn currency_arithmetic_stays_on_its_scale() {
    let values = [
        ("a", FieldValue::Currency(12_500)),
        ("b", FieldValue::Currency(2_500)),
    ];
    assert_eq!(
        eval("[a] + [b]", &values),
        Ok(FieldValue::Currency(15_000)),
        "1.25 + 0.25 stays 1.50"
    );
    assert_eq!(
        eval("[a] - [b]", &values),
        Ok(FieldValue::Currency(10_000)),
        "1.25 - 0.25 stays 1.00"
    );
    assert_eq!(
        eval("[a] / [b]", &values),
        Ok(FieldValue::Currency(50_000)),
        "1.25 / 0.25 is 5.00, not a float"
    );
    assert_eq!(
        eval("[a] + 0.5", &values),
        Ok(FieldValue::Float(1.75)),
        "a float operand widens the pair"
    );
    let zero = eval(
        "[a] / [zero]",
        &[
            ("a", FieldValue::Currency(12_500)),
            ("zero", FieldValue::Currency(0)),
        ],
    )
    .expect_err("a currency divisor of zero is refused");
    assert!(zero.to_string().contains("division by zero"), "{zero}");
}

/// The decimal family subtracts and multiplies on its raw scaled
/// integers too.
#[test]
fn decimal_arithmetic_keeps_its_family() {
    let values = [("Amount", FieldValue::Decimal(2_550))];
    assert_eq!(
        eval("[Amount] - 50", &values),
        Ok(FieldValue::Decimal(2_500))
    );
    assert_eq!(
        eval("[Amount] * 2", &values),
        Ok(FieldValue::Decimal(5_100))
    );
}

/// `\` and `Mod` truncate toward zero after VBA rounding, and a zero
/// divisor is a precise runtime error.
#[test]
fn integer_division_truncates_and_refuses_a_zero_divisor() {
    assert_eq!(eval("7 \\ 2", &[]), Ok(FieldValue::Integer(3)));
    assert_eq!(eval("7 Mod 2", &[]), Ok(FieldValue::Integer(1)));
    assert_eq!(
        eval("2.5 \\ 1", &[]),
        Ok(FieldValue::Integer(2)),
        "the operand rounds to the even neighbour first"
    );
    let error = eval("7 Mod 0", &[]).expect_err("a zero divisor is refused");
    assert!(error.to_string().contains("division by zero"), "{error}");
}

/// Unary negation covers every numeric family.
#[test]
fn negation_covers_the_numeric_families() {
    assert_eq!(eval("-7", &[]), Ok(FieldValue::Integer(-7)));
    assert_eq!(eval("-1.5", &[]), Ok(FieldValue::Float(-1.5)));
    assert_eq!(
        eval("-[Amount]", &[("Amount", FieldValue::Decimal(2_550))]),
        Ok(FieldValue::Decimal(-2_550))
    );
    assert_eq!(
        eval("-[Price]", &[("Price", FieldValue::Currency(12_500))]),
        Ok(FieldValue::Currency(-12_500))
    );
}

/// A non-finite arithmetic result and a float division by zero are
/// runtime errors, not an infinity in the result family.
#[test]
fn non_finite_results_are_refused() {
    let big = [("big", FieldValue::Float(1e308))];
    let overflow = eval("[big] * [big]", &big).expect_err("the product overflows");
    assert!(overflow.to_string().contains("not finite"), "{overflow}");
    let zero = eval("1.5 / 0", &[]).expect_err("division by zero");
    assert!(zero.to_string().contains("division by zero"), "{zero}");
    assert_eq!(eval("2.5 - 1.0", &[]), Ok(FieldValue::Float(1.5)));
}

/// The ordering seam resolves a boolean against a currency through the
/// float view (VBA `True` is -1), so the two families stay comparable
/// instead of erroring.
#[test]
fn ordering_compares_a_currency_against_a_boolean() {
    assert_eq!(
        field_ord(&FieldValue::Currency(15_000), &FieldValue::Boolean(true)),
        Ok(std::cmp::Ordering::Greater),
        "1.5 is greater than -1"
    );
    assert_eq!(
        field_ord(&FieldValue::Boolean(false), &FieldValue::Currency(1)),
        Ok(std::cmp::Ordering::Less),
        "0 is less than 0.0001"
    );
}
