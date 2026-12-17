#![allow(clippy::unwrap_used)]

//! An array that is too large for the memory is an error in the cell that asks
//! for it, and not the end of the program.

use crate::test::util::new_empty_model;

#[test]
fn an_array_that_does_not_fit_is_an_error() {
    let long = "SEQUENCE(1000000)";
    let wide = "SEQUENCE(1,16384)";
    let mut model = new_empty_model();
    model._set("D1", "7");
    for formula in [
        format!("=SUM({long}+{wide})"),
        format!("=ROWS({long}={wide})"),
        format!("=ROWS({long}&{wide})"),
        format!("=ROWS(EXACT({long},{wide}))"),
        format!("=ROWS(IF({long},{wide},1))"),
        format!("=ROWS(IFERROR({long},{wide}))"),
        format!("=ROWS(DATE({long},{wide},1))"),
        format!("=SUM(MMULT({long},{wide}))"),
        format!("=ROWS(HSTACK({long},{wide}))"),
        format!("=ROWS(VSTACK({long},{wide}))"),
        "=ROWS(EXPAND(1,1048576,16384))".to_string(),
        "=ROWS(WRAPROWS(1,1E9))".to_string(),
        "=ROWS(WRAPCOLS(1,1E9))".to_string(),
        "=SUM(A2:XFD1048576*1)".to_string(),
        "=IFERROR(ROWS(FILTER(A2:XFD1048576,1)),3)".to_string(),
        "=SUM(MMULT(A2:XFD1048576,A2:XFD1048576))".to_string(),
    ] {
        model._set("A1", &formula);
        model._set("B1", "=D1*2");
        model.evaluate();
        assert_eq!(model._get_text("A1"), "#ERROR!", "{formula}");
        assert_eq!(model._get_text("B1"), "14", "the other cells: {formula}");
    }
}

#[test]
fn an_array_that_doubles_again_and_again_is_an_error() {
    for doubled in [
        "VSTACK(a,a)",
        "HSTACK(a,a)",
        "TOCOL(HSTACK(a,a))",
        "TRANSPOSE(VSTACK(a,a))",
        "EXPAND(a,ROWS(a)*2,COLUMNS(a),1)",
        "VSTACK(a,a)&\"x\"",
        "IF(VSTACK(a,a)=1,VSTACK(a,a),1)",
    ] {
        let mut model = new_empty_model();
        model._set(
            "A1",
            &format!("=SUM(REDUCE(1,SEQUENCE(100),LAMBDA(a,b,{doubled})))"),
        );
        model._set(
            "A2",
            &format!("=ROWS(REDUCE(1,SEQUENCE(5),LAMBDA(a,b,{doubled})))"),
        );
        model.evaluate();
        assert_eq!(model._get_text("A1"), "#ERROR!", "{doubled}");
        assert_ne!(model._get_text("A2"), "#ERROR!", "{doubled}");
    }
    // And its text, while it is small
    let mut model = new_empty_model();
    model._set("D1", "=REPT(\"x\",32000)");
    model._set(
        "A1",
        "=ROWS(REDUCE(D1,SEQUENCE(100),LAMBDA(a,b,VSTACK(a,a))))",
    );
    model._set(
        "A2",
        "=ROWS(REDUCE(D1,SEQUENCE(100),LAMBDA(a,b,HSTACK(a,a))))",
    );
    model.evaluate();
    assert_eq!(model._get_text("A1"), "#ERROR!");
    assert_eq!(model._get_text("A2"), "#ERROR!");
}

#[test]
fn an_array_with_too_much_text_is_an_error() {
    let mut model = new_empty_model();
    model._set("D1", "=REPT(\"x\",32000)");
    for formula in [
        "=ROWS(EXPAND(1,100000,1,D1))",
        "=ROWS(WRAPROWS(1,100000,D1))",
        "=ROWS(SEQUENCE(100000)&D1)",
        "=ROWS(IF(SEQUENCE(100000),D1,1))",
        "=ROWS(IFNA(IF(SEQUENCE(100000),NA()),D1))",
        "=ROWS(CHOOSE(IF(SEQUENCE(100000),1),D1))",
        "=ROWS(LEFT(D1,SEQUENCE(100000)+31000))",
        "=ROWS(MAKEARRAY(100000,1,LAMBDA(r,c,D1)))",
        "=ROWS(MAP(SEQUENCE(100000),LAMBDA(x,D1)))",
        "=ROWS(SCAN(0,SEQUENCE(100000),LAMBDA(a,x,D1)))",
        "=ROWS(BYROW(SEQUENCE(100000),LAMBDA(x,D1)))",
        "=ROWS(BYCOL(TRANSPOSE(SEQUENCE(100000)),LAMBDA(x,D1)))",
    ] {
        model._set("A1", formula);
        model.evaluate();
        assert_eq!(model._get_text("A1"), "#ERROR!", "{formula}");
    }
}

#[test]
fn arrays_go_together_as_they_did() {
    let mut model = new_empty_model();
    model._set("A1", "=SUM(SEQUENCE(1000)+SEQUENCE(1,100))");
    model._set("A2", "=SUM(MMULT(SEQUENCE(3),SEQUENCE(1,3)))");
    model._set("A3", "=ROWS(EXPAND(1,5,2,\"a\"))");
    model._set("A4", "=SUM(IFERROR(E:E*1,0))");
    model._set("E7", "5");
    model.evaluate();
    assert_eq!(model._get_text("A1"), "55100000");
    assert_eq!(model._get_text("A2"), "36");
    assert_eq!(model._get_text("A3"), "5");
    assert_eq!(model._get_text("A4"), "5");
}
