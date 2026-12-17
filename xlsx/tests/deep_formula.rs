#![allow(clippy::unwrap_used)]

use std::io::{BufWriter, Cursor};

use ironcalc::base::Model;
use ironcalc::export::save_xlsx_to_writer;
use ironcalc::import::load_from_xlsx_bytes;

/// A file opens whatever formulas it has: one that is nested too deeply is an
/// error in its cell, and is written again as it was.
#[test]
fn a_file_with_a_formula_that_is_too_deep_opens() {
    let deep = format!("={}1{}", "(".repeat(20_000), ")".repeat(20_000));
    let long = format!("=1{}", "+1".repeat(20_000));
    let mut model = Model::new_empty("deep", "en", "UTC", "en").unwrap();
    model.set_user_input(0, 1, 1, deep.clone()).unwrap();
    model.set_user_input(0, 2, 1, long.clone()).unwrap();
    model
        .set_user_input(0, 3, 1, "=SUM(1,2)".to_string())
        .unwrap();
    model.evaluate();
    let save = |model: &Model| {
        let writer = BufWriter::new(Cursor::new(Vec::new()));
        let writer = save_xlsx_to_writer(model, writer).unwrap();
        writer.into_inner().unwrap().into_inner()
    };
    let workbook = load_from_xlsx_bytes(&save(&model), "deep", "en", "UTC").unwrap();
    let mut loaded = Model::from_workbook(workbook, "en").unwrap();
    loaded.evaluate();
    let shown = |model: &Model, row| model.get_formatted_cell_value(0, row, 1).unwrap();
    assert_eq!(shown(&loaded, 1), "#ERROR!");
    assert_eq!(shown(&loaded, 2), "#ERROR!");
    assert_eq!(shown(&loaded, 3), "3");
    assert!(loaded.get_cell_formula(0, 1, 1).unwrap().unwrap() == deep);
    assert!(loaded.get_cell_formula(0, 2, 1).unwrap().unwrap() == long);
    loaded.set_user_input(0, 1, 1, "=A3+1".to_string()).unwrap();
    loaded.evaluate();
    assert_eq!(shown(&loaded, 1), "4");
}
