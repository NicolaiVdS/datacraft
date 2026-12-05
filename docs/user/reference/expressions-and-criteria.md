# Expressions and criteria

This page lists the expression language and the criteria forms a
datasheet, a query and a filter builder accept. It is a reference page;
the SQL window is a different dialect and is named separately.

Status: checked against the build of 2026-12-05.

## Expression syntax

- **Field references:** a bare name (`Price`) or a bracketed name
  (`[Unit Price]`); a qualified name uses a dot (`Bikes.Price`).
- **Literals:** numbers (`42`, `2.5`), text in double or single quotes
  (`"A*"`, `'text'`), dates in hashes (`#2026-12-04#`,
  `#2026-12-04 15:30#`), `True`, `False`, `Null`.
- **Operators:** `+`, `-`, `*`, `/`, `\` (integer division), `&` (text
  concatenation), the comparisons `=`, `<>`, `<`, `<=`, `>`, `>=`, and
  `And`, `Or`, `Not`.
- **Grouping:** parentheses; `&` binds like an arithmetic operator and
  comparisons return a boolean.
- **Three-valued `Null`:** a comparison with `Null` is neither true nor
  false; `Is Null` and `Nz` are the explicit ways to handle it.

## Functions

| Family | Functions |
| --- | --- |
| **Logic** | `IIf(condition, when_true, when_false)`, `Nz(value[, fallback])`, `IsNull(value)`, `IsNumeric(value)` |
| **Conversion** | `CStr(value)`, `Format(value, format)` |
| **Date and time** | `Year`, `Month`, `Day`, `Hour`, `Minute`, `DateSerial(year, month, day)` |
| **Text** | `Len`, `Left`, `Right`, `Mid`, `UCase`, `LCase`, `Trim`, `LTrim`, `RTrim`, `InStr`, `Asc`, `Chr` |
| **Math** | `Abs`, `Int`, `Fix`, `Round(value[, digits])`, `Sqr` |

Function names are case-insensitive. A wrong argument count or an unknown
name answers with the function and the reason; it never evaluates to a
silent zero.

## Criteria in the QBE grid and datasheet

A column's criterion is one expression in the criteria dialect:

| Form | Example |
| --- | --- |
| Comparison | `> 100`, `<> "done"`, `<= #2026-12-04#` |
| `Like` | `Like "A*"`, `Like "?e??"` |
| Bare wildcard | `*e*` on a text column — the implicit `Like` |
| `Null` test | `Is Null` |

- Criteria on different columns are ANDed; a second `or:` row in the QBE
  grid ORs the alternatives.
- `Like` uses `*` for any run, `?` for one character and `#` for one
  digit. Text equality is case-sensitive; `Like` is case-insensitive.
- A comparison literal is coerced to the column's kind; a decimal accepts
  its declared-scale form as well as the raw scaled integer.
- Right-click a criteria cell and choose **Expression…** to edit it in the
  **Expression** window; **Apply** writes the expression back into the
  cell.
- `Between`, `In`, `Not Like` and `Is Not Null` are recognized and
  answered with an `unsupported` reason instead of degrading to equality.

The **Filter Builder** offers the same comparison subset (`=`, `<>`, `<`,
`<=`, `>`, `>=`, `Like`) over one or more conditions, ANDed. It refuses an
OR group or the same column twice with a precise reason; the **Text**
pane is the escape hatch for the raw criteria.

## Refusals

| Message | Cause |
| --- | --- |
| `unknown function ...` | The name is outside the table above |
| `... expects N argument(s)` | The arity is wrong |
| `expected a number value, found a text value` | The operand family does not fit |
| `... is not a supported criteria form` | `Between`, `In`, `Not Like`, `Is Not Null` or another unsupported form |
| A parse failure with a position | A malformed expression, an unclosed quote or bracket |

A refusal names the function, field or position; nothing is guessed.

## Where not to use this language

The **SQL** window is not the expression or criteria dialect. It runs one
`SELECT`/`WITH` with SQLite semantics: `%` wildcards, no Access `IIf` or
`Nz`, and no writes. Use the expression window or a QBE criterion for the
Access-style language.

## Next

- [Data types](data-types.md) — what a value can be.
- [Build a query](../how-to/build-a-query.md) — the grid that uses these
  criteria.
