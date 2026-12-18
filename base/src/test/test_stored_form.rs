#![allow(clippy::unwrap_used)]

//! The stored form of a workbook reads what was stored before it had a
//! version, and refuses what a later version stored.

use crate::Model;

/// Stored by the model before the stored form had a version: two sheets,
/// texts, numbers, formulas across them, a defined name, styles, a merge,
/// frozen rows, a column width and a row height.
const STORED_V0: &[u8] = include_bytes!("stored/workbook_v0.bin");

/// The workbook of version 0 stored by the model of version 2, with a chart
/// on the first sheet and an image on the second.
const STORED_V2: &[u8] = include_bytes!("stored/workbook_v2.bin");

/// The workbook of version 2 stored by the model of version 3, with
/// `=SUM(1,` typed in Sheet1!A9, which that model kept as `=SUM(1,)`.
const STORED_V3: &[u8] = include_bytes!("stored/workbook_v3.bin");

fn check(model: &mut Model) {
    model.evaluate();
    assert_eq!(model._get_text("Sheet1!A3"), *"Item 3");
    assert_eq!(model._get_text("Sheet1!B7"), *"200.00");
    assert_eq!(model._get_formula("Sheet1!B7"), *"=SUM(B2:B6)");
    assert_eq!(model._get_text("Sheet2!A1"), *"400");
    assert_eq!(model._get_text("Sheet2!A2"), *"200");
    assert_eq!(model._get_text("Sheet2!A3"), *"TRUE");
    let style = model.get_style_for_cell(0, 1, 1).unwrap();
    assert!(style.font.b);
    let worksheet = model.workbook.worksheet(0).unwrap();
    assert_eq!(worksheet.frozen_rows, 1);
    assert_eq!(worksheet.merged_cells.len(), 1);
    assert_eq!(model.get_row_height(0, 3).unwrap(), 30.0);
}

#[test]
fn a_workbook_stored_before_versions_is_read() {
    let mut model = Model::from_bytes(STORED_V0, "en").unwrap();
    check(&mut model);
    // Stored again, it has a version, and reads the same
    let bytes = model.to_bytes();
    assert!(bytes.starts_with(b"\0ICW"));
    assert_eq!(&bytes[4..6], &4u16.to_le_bytes());
    let mut again = Model::from_bytes(&bytes, "en").unwrap();
    check(&mut again);
    assert_eq!(again.to_bytes(), bytes);
}

#[test]
fn a_workbook_of_version_1_is_read() {
    // Version 1 is the layout of version 0 behind the mark
    let mut bytes = b"\0ICW".to_vec();
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(STORED_V0);
    let mut model = Model::from_bytes(&bytes, "en").unwrap();
    check(&mut model);
    assert!(model.workbook.media.is_empty());
    assert!(model
        .workbook
        .worksheets
        .iter()
        .all(|w| w.drawings.is_empty()));
}

#[test]
fn a_workbook_of_version_2_is_read() {
    assert_eq!(&STORED_V2[4..6], &2u16.to_le_bytes());
    let mut model = Model::from_bytes(STORED_V2, "en").unwrap();
    check(&mut model);
    assert_eq!(model.get_drawings(0).unwrap()[0].name, "Chart 1");
    assert_eq!(model.get_drawings(1).unwrap()[0].description, "logo");
    assert_eq!(model.workbook.media.len(), 1);
    assert_eq!(
        model.workbook.settings.date_system,
        crate::types::DateSystem::IronCalc
    );
    assert!(model.workbook.named_functions.is_empty());
    // Stored again it is version 4, and reads the same
    let bytes = model.to_bytes();
    assert_eq!(&bytes[4..6], &4u16.to_le_bytes());
    let mut again = Model::from_bytes(&bytes, "en").unwrap();
    check(&mut again);
    assert_eq!(
        again.get_drawings(0).unwrap(),
        model.get_drawings(0).unwrap()
    );
    assert_eq!(again.to_bytes(), bytes);
}

#[test]
fn a_workbook_of_version_3_is_read() {
    assert_eq!(&STORED_V3[4..6], &3u16.to_le_bytes());
    let mut model = Model::from_bytes(STORED_V3, "en").unwrap();
    check(&mut model);
    assert_eq!(model.get_drawings(0).unwrap()[0].name, "Chart 1");
    assert!(model
        .workbook
        .worksheets
        .iter()
        .all(|w| w.auto_filter.is_none()));
    // its formulas, in R1C1 and in English then, are read as such
    assert_eq!(model._get_formula("Sheet1!A9"), *"=SUM(1,)");
    assert_eq!(model._get_text("Sheet1!A9"), *"1");
    let bytes = model.to_bytes();
    assert_eq!(&bytes[4..6], &4u16.to_le_bytes());
    let mut again = Model::from_bytes(&bytes, "en").unwrap();
    check(&mut again);
    assert_eq!(again._get_formula("Sheet1!A9"), *"=SUM(1,)");
}

#[test]
fn a_later_version_or_a_broken_form_is_refused() {
    let model = Model::from_bytes(STORED_V0, "en").unwrap();
    let mut bytes = model.to_bytes();
    bytes[4] = 9;
    let error = Model::from_bytes(&bytes, "en").err().unwrap();
    assert!(error.contains("later version"), "{error}");
    assert!(Model::from_bytes(b"\0ICW", "en").is_err());
    assert!(Model::from_bytes(b"\0ICW\x01\x00garbage", "en").is_err());
}
