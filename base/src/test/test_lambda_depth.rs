#![allow(clippy::unwrap_used)]

//! A lambda that calls itself takes stack with each call. However deep it goes,
//! it is an error in its cell and not the end of the program.

use crate::test::util::new_empty_model;

/// What `formula` comes to on a thread with `stack` bytes of stack.
fn on_stack(stack: usize, formula: &str) -> String {
    let formula = formula.to_string();
    let evaluate = move || {
        let mut model = new_empty_model();
        model._set("A1", &formula);
        model._set("B1", "=1+1");
        model.evaluate();
        assert_eq!(model._get_text("B1"), "2");
        model._get_text("A1")
    };
    let thread = std::thread::Builder::new()
        .stack_size(stack)
        .spawn(evaluate);
    thread.unwrap().join().unwrap()
}

#[test]
fn a_lambda_without_an_end_is_an_error() {
    for formula in [
        "=LET(f,LAMBDA(g,n,g(g,n+1)),f(f,0))",
        "=LET(f,LAMBDA(g,n,1+SUM(1,IFERROR(g(g,n+1)+1,NA()))),f(f,0))",
        "=LET(f,LAMBDA(g,n,LET(a,n*2,b,IF(TRUE,SUM(1,g(g,a))),a+b)),f(f,0))",
        "=LET(f,LAMBDA(g,n,SUM(MAP({1},LAMBDA(x,g(g,x))))),f(f,0))",
        "=LET(f,LAMBDA(g,n,REDUCE(0,{1},LAMBDA(a,x,g(g,x)))),f(f,0))",
        "=LET(f,LAMBDA(g,n,SUM(SCAN(0,{1},LAMBDA(a,x,g(g,x))))),f(f,0))",
        "=LET(f,LAMBDA(g,n,SUM(BYROW({1},LAMBDA(x,g(g,x))))),f(f,0))",
        "=LET(f,LAMBDA(g,n,SUM(MAKEARRAY(1,1,LAMBDA(r,c,g(g,r))))),f(f,0))",
    ] {
        let text = on_stack(1024 * 1024, formula);
        assert!(
            ["#NUM!", "#N/A"].contains(&text.as_str()),
            "{formula} {text}"
        );
    }
}

#[test]
fn a_lambda_goes_as_deep_as_it_may_on_any_stack() {
    let sum = |n: usize| format!("=LET(f,LAMBDA(g,n,IF(n=0,0,n+g(g,n-1))),f(f,{n}))");
    for stack in [1024 * 1024, 16 * 1024 * 1024] {
        assert_eq!(on_stack(stack, &sum(10)), "55");
        assert_eq!(on_stack(stack, &sum(1000)), "500500");
        assert_eq!(on_stack(stack, &sum(1100)), "#NUM!");
    }
}

#[test]
fn a_deep_lambda_reads_formulas_as_any_other_does() {
    let mut model = new_empty_model();
    model._set(
        "A1",
        "=LET(f,LAMBDA(g,n,IF(n=0,C1+D1,n+g(g,n-1))),f(f,500))",
    );
    // Both are evaluated after it, the second with a lambda as deep
    model._set("C1", "=C2+1");
    model._set("C2", "=LET(f,LAMBDA(g,n,IF(n=0,0,1+g(g,n-1))),f(f,900))");
    model._set("D1", "5");
    model._set("E1", "=A1+1");
    model.evaluate();
    assert_eq!(model._get_text("C1"), "901");
    assert_eq!(model._get_text("A1"), "126156");
    assert_eq!(model._get_text("E1"), "126157");
    model._set("D1", "6");
    model.evaluate();
    assert_eq!(model._get_text("A1"), "126157");
}
