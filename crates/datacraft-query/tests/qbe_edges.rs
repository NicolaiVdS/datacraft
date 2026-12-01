//! Behaviour edges of the QBE grid model (step 7.2, item H26).
//!
//! The crate's unit tests construct grids through `fields.push`; this
//! suite drives the same model through the public cell API, the seam the
//! command bus and every client use. It pins the grid-growth rules, the
//! value-type contract per row kind and the precise structural errors,
//! asserting on the document state and on the error values only.

use datacraft_query::qbe::{QbeField, QbeRow, QbeValue, QueryDef, QueryError, SortOrder};

fn text(value: &str) -> QbeValue {
    QbeValue::Text(value.to_owned())
}

fn field(name: &str) -> QbeField {
    QbeField {
        name: name.to_owned(),
        shown: true,
        sort: SortOrder::None,
        criteria: Vec::new(),
    }
}

#[test]
fn the_table_row_takes_a_name_and_lands_in_the_document() {
    let mut def = QueryDef::new("q", "old");
    assert_eq!(
        def.set_cell(QbeRow::Table, 0, text("Customers")),
        Ok(()),
        "the Table row is a free name at the model seam"
    );
    assert_eq!(def.table, "Customers");
    assert_eq!(
        def.set_cell(QbeRow::Table, 0, QbeValue::Bool(true)),
        Err(QueryError::InvalidCell {
            detail: "the Table row takes a name".to_owned(),
        })
    );
    assert_eq!(def.table, "Customers", "a rejected edit changes nothing");
}

#[test]
fn field_cells_extend_the_grid_one_column_at_a_time() {
    let mut def = QueryDef::new("q", "Customers");
    assert_eq!(def.set_cell(QbeRow::Field, 0, text("name")), Ok(()));
    assert_eq!(
        def.fields,
        vec![field("name")],
        "the first Field edit creates a visible, unsorted column"
    );
    assert_eq!(def.set_cell(QbeRow::Field, 1, text("id")), Ok(()));
    assert_eq!(def.fields.len(), 2);
    assert_eq!(def.fields[1].name, "id");
}

#[test]
fn field_cells_reject_duplicates_including_the_growing_column() {
    let mut def = QueryDef::new("q", "Customers");
    def.set_cell(QbeRow::Field, 0, text("name"))
        .expect("the first column");
    assert_eq!(
        def.set_cell(QbeRow::Field, 1, text("NAME")),
        Err(QueryError::DuplicateField {
            field: "NAME".to_owned(),
        }),
        "a new column may not repeat an existing name (case-insensitive)"
    );
    assert_eq!(def.fields.len(), 1, "the rejected column was not appended");
    assert_eq!(
        def.set_cell(QbeRow::Field, 0, text("Name")),
        Ok(()),
        "renaming a column to its own spelling stays allowed"
    );
}

#[test]
fn show_cells_toggle_the_visibility_flag() {
    let mut def = QueryDef::new("q", "Customers");
    def.set_cell(QbeRow::Field, 0, text("name"))
        .expect("the column");
    assert_eq!(def.set_cell(QbeRow::Show, 0, QbeValue::Bool(false)), Ok(()));
    assert!(!def.fields[0].shown);
    assert_eq!(def.set_cell(QbeRow::Show, 0, QbeValue::Bool(true)), Ok(()));
    assert!(def.fields[0].shown);
}

#[test]
fn criteria_reject_empty_text_and_checkbox_values() {
    let mut def = QueryDef::new("q", "Customers");
    def.set_cell(QbeRow::Field, 0, text("name"))
        .expect("the column");
    assert_eq!(
        def.set_cell(QbeRow::Criteria(0), 0, text("")),
        Err(QueryError::InvalidCell {
            detail: "criteria must not be empty".to_owned(),
        }),
        "an empty cell cannot become a criterion"
    );
    assert_eq!(
        def.set_cell(QbeRow::Criteria(0), 0, QbeValue::Bool(false)),
        Err(QueryError::InvalidCell {
            detail: "the Criteria row takes text".to_owned(),
        })
    );
    assert!(def.fields[0].criteria.is_empty());
    assert_eq!(
        def.set_cell(QbeRow::Criteria(0), 0, text("Like 'A*'")),
        Ok(())
    );
    assert_eq!(def.fields[0].criteria, ["Like 'A*'"]);
}

#[test]
fn grid_edits_keep_the_stored_cell_values_verbatim() {
    let mut def = QueryDef::new("q", "");
    def.set_cell(QbeRow::Table, 0, text(" Customers "))
        .expect("the table cell");
    def.set_cell(QbeRow::Field, 0, text(" name "))
        .expect("the field cell");
    def.set_cell(QbeRow::Sort, 0, text("descending"))
        .expect("the sort cell");
    def.set_cell(QbeRow::Criteria(0), 0, text("  > 5  "))
        .expect("the criteria cell");
    assert_eq!(def.table, " Customers ", "dispatch owns trimming");
    assert_eq!(def.fields[0].name, " name ");
    assert_eq!(def.fields[0].sort, SortOrder::Descending);
    assert_eq!(def.fields[0].criteria, ["  > 5  "]);
}
