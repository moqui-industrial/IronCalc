#![allow(clippy::unwrap_used)]

//! An evaluation with a time limit: what is done in time keeps its value, what
//! is not is `#CALC!`, "not calculated in time", and an evaluation of the
//! changes runs it again only when its formula or what it read is written.

use std::time::Duration;

use crate::test::util::new_empty_model;
use crate::Model;

/// A formula in B1 done at once, a long SUM in B2 and a formula after it in
/// B3 that reads B1. The clock is looked at every 1,024 nodes, cells and rows,
/// so with no time at all B1 is done before the first look, B2 is not.
fn model<'a>() -> Model<'a> {
    let mut model = new_empty_model();
    for row in 1..=5000 {
        model._set(&format!("E{row}"), "1");
    }
    model._set("B1", "=1+1");
    model._set("B2", "=SUM(E1:E5000)");
    model._set("B3", "=B1*3");
    model
}

fn late(model: &Model) -> Vec<String> {
    model
        .late_cells()
        .iter()
        .map(|cell| format!("{}{}", (b'A' + cell.column as u8 - 1) as char, cell.row))
        .collect()
}

#[test]
fn what_is_not_done_in_time_is_an_error_and_the_rest_keeps_its_value() {
    let mut model = model();
    model.set_evaluation_time_limit(Some(Duration::ZERO));
    model.evaluate();
    assert_eq!(model._get_text("B1"), "2");
    assert_eq!(model._get_text("B2"), "#CALC!");
    assert_eq!(model._get_text("B3"), "#CALC!");
    assert_eq!(late(&model), ["B2", "B3"]);
    let cell = model
        .workbook
        .worksheet(0)
        .unwrap()
        .cell(2, 2)
        .unwrap()
        .into_owned();
    assert!(
        format!("{cell:?}").contains(crate::evaluation::NOT_IN_TIME),
        "{cell:?}"
    );

    // With time again, a change elsewhere runs none of them
    model.set_evaluation_time_limit(None);
    model._set("Z1", "5");
    model.evaluate_changes();
    assert_eq!(model._get_text("B2"), "#CALC!");
    assert_eq!(late(&model), ["B2", "B3"]);
    // what B2 read is written: it runs again; B3 read nothing yet
    model._set("E1", "2");
    model.evaluate_changes();
    assert_eq!(model._get_text("B2"), "5001");
    assert_eq!(late(&model), ["B3"]);
    // its formula written, B3 runs again
    model._set("B3", "=B1*4");
    model.evaluate_changes();
    assert_eq!(model._get_text("B3"), "8");
    assert!(late(&model).is_empty());
}

#[test]
fn a_full_evaluation_runs_the_late_formulas_again() {
    let mut model = model();
    model.set_evaluation_time_limit(Some(Duration::ZERO));
    model.evaluate();
    assert_eq!(late(&model), ["B2", "B3"]);
    model.set_evaluation_time_limit(None);
    model.evaluate();
    assert_eq!(model._get_text("B2"), "5000");
    assert_eq!(model._get_text("B3"), "6");
    assert!(late(&model).is_empty());
}

#[test]
fn with_a_limit_that_is_not_reached_nothing_changes() {
    let mut model = model();
    model.set_evaluation_time_limit(Some(Duration::from_secs(60)));
    model.evaluate();
    assert_eq!(model._get_text("B2"), "5000");
    assert_eq!(model._get_text("B3"), "6");
    assert!(model.late_cells().is_empty());
}
