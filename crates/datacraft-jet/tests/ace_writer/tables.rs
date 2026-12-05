use super::*;

/// Creating a table on an ACE file appends usage/TDEF/data pages and a
/// catalog row; every original page outside the catalog set is untouched.
#[test]
fn create_table_appends_and_catalogues_on_ace_files() {
    for name in write_fixtures() {
        let before = fixture(name);
        let reader = Jet4TableReader::new(before.clone()).expect("pristine file decodes");
        let baseline = user_tables(&reader);
        let mut writer = Jet4Writer::new(before.clone()).expect("writer opens ACE");
        // A created table also receives its ACL rows in MSysACEs (49.2).
        let mut allowed = catalog_page_set(&writer);
        allowed.extend(support::aces_page_set(&reader, &writer));

        let columns = vec![
            JetColumn::new("id", JetType::LongInt, 0x03, 0, 0, 4),
            JetColumn::new("name", JetType::Text, 0x02, 1, 0, 80),
            JetColumn::new("active", JetType::Bool, 0x01, 2, 0, 0),
        ];
        let people_tdef = writer
            .create_table("People", &columns)
            .expect("create on ACE");
        let row = [
            StorageValue::Int(7),
            StorageValue::Text("Ada".into()),
            StorageValue::Bit(true),
        ];
        writer
            .insert_row(people_tdef, &row)
            .expect("insert into the new table");
        let after = writer.into_file();

        assert_eq!(
            after.len() - before.len(),
            3 * PAGE,
            "{name}: three pages appended"
        );
        assert_only_these_changed(&before, &after, &allowed, name);
        // The three appended pages are allocated in the global free map.
        let appended_writer = Jet4Writer::new(after.clone()).expect("reopens");
        let global = appended_writer.global_free_map().expect("global free map");
        for page in (before.len() / PAGE) as u32..(after.len() / PAGE) as u32 {
            assert!(
                !global.owns_free(page),
                "{name}: appended page {page} is unallocated"
            );
        }
        assert_maps_consistent(&appended_writer);

        let reopened = Jet4TableReader::new(after).expect("written file decodes");
        let mut tables = user_tables(&reopened);
        assert_eq!(
            tables.len(),
            baseline.len() + 1,
            "{name}: People is catalogued"
        );
        let people = tables
            .drain(..)
            .find(|(table, _)| table == "People")
            .expect("People");
        assert_eq!(
            people.1, people_tdef,
            "{name}: the TDEF page is the identity"
        );
        let rows = reopened.read_table(people.1).expect("People reads").rows;
        assert_eq!(rows, [row], "{name}: the row persists");
    }
}

/// Dropping a real fixture table frees exactly its pages (0xFF fill), keeps
/// the catalog consistent and preserves every other page.
#[test]
fn drop_table_removes_a_real_ace_table_and_frees_its_pages() {
    for name in write_fixtures() {
        let before = fixture(name);
        let reader = Jet4TableReader::new(before.clone()).expect("pristine file decodes");
        let mut writer = Jet4Writer::new(before.clone()).expect("writer opens ACE");
        let mut allowed = catalog_page_set(&writer);

        let tdef = table1_tdef(&reader);
        // Index leaves belong to the drop's page set (M66).
        let (freed, index_pages) = support::drop_freed_pages(&writer, tdef);
        assert!(!index_pages.is_empty(), "{name}: Table1 has indexes");
        allowed.extend(freed.iter().copied());

        writer.drop_table(tdef).expect("drop the fixture table");
        let after = writer.into_file();

        assert_only_these_changed(&before, &after, &allowed, name);
        support::assert_released_in_global_map(
            &Jet4Writer::new(after.clone()).expect("reopens"),
            &index_pages,
            name,
        );
        // Every page the dropped table owned carries the documented freed
        // pattern; the catalog's pages keep their content.
        for page in &freed {
            let base = *page as usize * PAGE;
            assert!(
                after[base..base + PAGE].iter().all(|&byte| byte == 0xFF),
                "{name}: freed page {page} must be 0xFF-filled"
            );
        }
        assert_maps_consistent(&Jet4Writer::new(after.clone()).expect("reopens"));

        let reopened = Jet4TableReader::new(after).expect("written file decodes");
        assert!(
            !user_tables(&reopened)
                .iter()
                .any(|(candidate, _)| candidate == "Table1"),
            "{name}: Table1 is gone"
        );
        reopened
            .read_table(CATALOG_TDEF_PAGE)
            .expect("the catalog itself still reads");
    }
}

/// ALTER TABLE on a real ACE table: an appended nullable field fills Null
/// into existing rows, a rename keeps row bytes stable (TDEF-only change).
#[test]
fn alter_table_extends_and_renames_on_ace_tables() {
    for name in write_fixtures() {
        let before = fixture(name);
        let reader = Jet4TableReader::new(before.clone()).expect("pristine file decodes");
        let tdef = table1_tdef(&reader);
        let data = reader.read_table(tdef).expect("rows decode");
        let first_column = data.schema.columns[0].name.clone();
        let old_column_count = data.schema.columns.len();
        let old_row_count = data.rows.len();
        let data_pages: Vec<u32> = {
            let writer = Jet4Writer::new(before.clone()).expect("writer opens ACE");
            writer.data_pages_of(tdef).collect()
        };

        // 1. Add a nullable field: rows gain a trailing Null.
        let add = SchemaChange::AddField {
            field: FieldDef::new("extra", FieldKind::Text { max_len: 20 }),
        };
        let mut writer = Jet4Writer::new(before.clone()).expect("writer opens ACE");
        writer.alter_table(tdef, &add).expect("add field");
        let after_add = writer.into_file();
        let mut allowed = data_pages.clone();
        allowed.push(tdef);
        assert_only_these_changed(&before, &after_add, &allowed, name);
        let reopened = Jet4TableReader::new(after_add.clone()).expect("written file decodes");
        let data = reopened.read_table(tdef).expect("table reads");
        assert_eq!(data.schema.columns.len(), old_column_count + 1, "{name}");
        assert_eq!(
            data.schema.columns.last().expect("appended").name,
            "extra",
            "{name}"
        );
        for row in &data.rows {
            assert_eq!(
                row.last(),
                Some(&StorageValue::Null),
                "{name}: rows gain Null"
            );
        }
        assert_eq!(data.rows.len(), old_row_count, "{name}");

        // 2. Rename the first field on the written buffer (its header region
        // is still the raw on-disk form ÔÇö no reader round-trip): TDEF only.
        let rename = SchemaChange::RenameField {
            field: first_column,
            new_name: "renamed_field".to_owned(),
        };
        let mut writer = Jet4Writer::new(after_add.clone()).expect("reopens");
        writer.alter_table(tdef, &rename).expect("rename field");
        let after_rename = writer.into_file();
        assert_eq!(
            changed_pages(&after_add, &after_rename),
            [tdef],
            "{name}: TDEF only"
        );
        let reopened = Jet4TableReader::new(after_rename).expect("written file decodes");
        let schema = reopened.read_table(tdef).expect("table reads").schema;
        assert_eq!(schema.columns[0].name, "renamed_field", "{name}");
    }
}

/// Unqualified ALTER shapes answer a precise Unsupported on ACE too and
/// leave the file untouched.
#[test]
fn unsupported_alters_stay_precise_on_ace_and_touch_nothing() {
    for name in write_fixtures() {
        let file = fixture(name);
        let reader = Jet4TableReader::new(file.clone()).expect("pristine file decodes");
        let tdef = table1_tdef(&reader);
        let mut writer = Jet4Writer::new(file).expect("writer opens ACE");
        let snapshot = writer.file().to_vec();

        let mut required = FieldDef::new("strict", FieldKind::Text { max_len: 5 });
        required.properties.required = true;
        let error = writer
            .alter_table(tdef, &SchemaChange::AddField { field: required })
            .expect_err("required fields need a default for existing rows");
        assert!(
            matches!(error, StorageError::Unsupported { .. }),
            "{name}: {error:?}"
        );

        assert_eq!(
            writer.file(),
            &snapshot,
            "{name}: rejected alters touch nothing"
        );
    }
}

/// The 2016 fixture is the read-only reference: the writer opens it but a
/// no-op pass leaves every byte ÔÇö and every decoded row ÔÇö unchanged.
#[test]
fn the_2016_fixture_is_a_stable_read_only_reference() {
    let file = fixture("attachmentsV2016.accdb");
    let before = Jet4TableReader::new(file.clone()).expect("pristine file decodes");
    let snapshot: Vec<(u32, Vec<Vec<StorageValue>>)> = user_tables(&before)
        .into_iter()
        .map(|(_, tdef)| {
            let rows = before.read_table(tdef).expect("rows decode").rows;
            (tdef, rows)
        })
        .collect();
    assert!(!snapshot.is_empty(), "the 2016 fixture carries user tables");

    let writer = Jet4Writer::new(file.clone()).expect("the writer opens ACE 2016");
    let after = writer.into_file();
    assert_eq!(after, file, "a no-op writer pass must not modify the file");

    let reopened = Jet4TableReader::new(after).expect("written file decodes");
    for (tdef, rows) in snapshot {
        assert_eq!(
            reopened.read_table(tdef).expect("table reads").rows,
            rows,
            "tdef {tdef}: rows unchanged"
        );
    }
}
