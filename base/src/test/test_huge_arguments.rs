#![allow(clippy::unwrap_used, clippy::panic)]

//! No function runs on without an end, or takes all the memory, whatever it is
//! given: a formula of one cell stops every other.

use std::sync::mpsc;
use std::time::Duration;

use crate::functions::Function;
use crate::language::get_language;
use crate::test::util::new_empty_model;

/// Evaluates each formula on a thread of its own, and names the one that does
/// not end.
fn all_end(formulas: Vec<String>) {
    let (done, next) = mpsc::channel();
    let asked = formulas.clone();
    std::thread::spawn(move || {
        let mut model = new_empty_model();
        for formula in asked {
            model._set("A1", &format!("=SUM({})", &formula[1..]));
            model.evaluate();
            if done.send(()).is_err() {
                return;
            }
        }
    });
    for formula in &formulas {
        if next.recv_timeout(Duration::from_secs(30)).is_err() {
            panic!("{formula} does not end, or ends the thread");
        }
    }
}

fn with_arguments(
    values: &[&str],
    counts: std::ops::RangeInclusive<usize>,
    mixed: usize,
) -> Vec<String> {
    let english = get_language("en").unwrap();
    let mut formulas = Vec::new();
    let mut dice = 88_172_645_463_325_252_u64;
    let mut roll = || {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        values[(dice % values.len() as u64) as usize]
    };
    for function in Function::into_iter() {
        let name = function.to_localized_name(english);
        for count in counts.clone() {
            let mut add = |arguments: Vec<&str>| {
                formulas.push(format!("={name}({})", arguments.join(",")));
            };
            for value in values {
                add(vec![*value; count]);
            }
            for _ in 0..mixed {
                add((0..count).map(|_| roll()).collect());
            }
        }
    }
    formulas
}

#[test]
fn every_function_ends_with_huge_numbers() {
    all_end(with_arguments(
        &[
            "1E18", "1E300", "1E9", "2", "0.5", "1E-9", "-1E18", "-1E300", "45000",
        ],
        1..=7,
        3,
    ));
}

#[test]
fn the_functions_that_went_on_without_an_end_have_a_result() {
    let mut model = new_empty_model();
    for (row, (formula, result)) in [
        ("=FACT(170)", "7.25742E+306"),
        ("=FACT(171)", "#NUM!"),
        ("=FACT(1E18)", "#NUM!"),
        ("=FACTDOUBLE(1E18)", "#NUM!"),
        ("=COMBIN(1E18,1E18-1)", "1"),
        ("=COMBIN(1E9,1E9-1)", "1000000000"),
        ("=COMBIN(1E18,5E17)", "#NUM!"),
        ("=COMBINA(3,1E9)", "5E+17"),
        ("=PERMUT(1E18,1E18)", "#NUM!"),
        ("=PERMUT(100,3)", "970200"),
        ("=MULTINOMIAL(1E18,1)", "1E+18"),
        ("=VDB(1E18,0,1E18,0,1E18)", "#NUM!"),
        ("=HYPGEOM.DIST(1E8,1E9,1E9,1E10,TRUE)", "#NUM!"),
        ("=BESSELJ(2,1E18)", "#NUM!"),
        ("=DOLLAR(1,1E18)", "#VALUE!"),
        ("=YEARFRAC(-1E18,1)", "#NUM!"),
        ("=DAYS360(1,-1E18)", "#NUM!"),
        ("=DATEDIF(-1E18,1,\"d\")", "#NUM!"),
        ("=WORKDAY(-1E18,1)", "#NUM!"),
        ("=EDATE(-1E18,1)", "#NUM!"),
        ("=CHOOSEROWS({1;2},-9.3E18)", "#VALUE!"),
        ("=CHOOSECOLS({1,2},-9.3E18)", "#VALUE!"),
        ("=F.DIST(1E300,1E300,1E300,TRUE)", "#NUM!"),
        ("=F.INV(1,30000,30000)", "#NUM!"),
        ("=F.INV(0.5,30000,30000)", "1"),
    ]
    .into_iter()
    .enumerate()
    {
        let cell = format!("A{}", row + 1);
        model._set(&cell, formula);
        model.evaluate();
        assert_eq!(model._get_text(&cell), result, "{formula}");
    }
}
