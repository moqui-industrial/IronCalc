#![allow(clippy::unwrap_used)]

use crate::test::util::new_empty_model;

#[test]
fn a_text_is_no_longer_than_a_cell_holds() {
    let mut model = new_empty_model();
    model._set("A1", r#"=REPT("x",32767)"#);
    model._set("A2", r#"=A1&"x""#);
    model._set("A3", "=CONCAT(A1,A1)");
    model._set("A4", "=CONCATENATE(A1,A1)");
    model._set("A5", r#"=TEXTJOIN(",",TRUE,A1,A1)"#);
    model._set("A6", r#"=SUBSTITUTE(A1,"x","yy")"#);
    model._set("A7", r#"=LEN(A1&"")"#);
    // A longer text is none on the way to a shorter one either
    model._set("A8", r#"=LEN(A1&"x")"#);
    // Characters count, not bytes
    model._set("A9", r#"=LEN(REPT("é",10000)&REPT("é",10000))"#);
    model.evaluate();
    for cell in ["A2", "A3", "A4", "A6", "A8"] {
        assert_eq!(model._get_text(cell), "#VALUE!", "{cell}");
    }
    // TEXTJOIN says so as Excel does
    assert_eq!(model._get_text("A5"), "#CALC!");
    assert_eq!(model._get_text("A7"), "32767");
    assert_eq!(model._get_text("A9"), "20000");
}

#[test]
fn texts_that_double_stay_small() {
    let mut model = new_empty_model();
    model._set("A1", r#"=REPT("x",1000)"#);
    for row in 2..=60 {
        model._set(&format!("A{row}"), &format!("=A{0}&A{0}", row - 1));
    }
    model.evaluate();
    assert_eq!(model._get_text("A6").len(), 32_000);
    assert_eq!(model._get_text("A7"), "#VALUE!");
    assert_eq!(model._get_text("A60"), "#VALUE!");
}

#[test]
fn a_long_text_is_read_as_it_is() {
    let mut model = new_empty_model();
    model._set("A1", &"x".repeat(40_000));
    model._set("B1", "=LEN(A1)");
    model._set("B2", "=LEN(UPPER(A1))");
    model._set("B3", "=LEN(IF(TRUE,A1,\"\"))");
    model._set("B4", "=LEN(LEFT(A1,39999))");
    model._set("B5", "=A1&\"y\"");
    model.evaluate();
    let shown = |cell: &str| model._get_text(cell);
    assert_eq!([shown("B1"), shown("B2"), shown("B3")], ["40000"; 3]);
    assert_eq!(shown("B4"), "39999");
    assert_eq!(shown("B5"), "#VALUE!", "what a formula makes fits a cell");
}
