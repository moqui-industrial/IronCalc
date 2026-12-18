#![allow(clippy::unwrap_used, clippy::panic)]

//! A formula is as deep as the parser lets it be, and whatever is done with it
//! takes no more stack than the thread has.

use crate::expressions::types::{Area, CellReferenceIndex};
use crate::stack::NONE_TO_BE_HAD;
use crate::test::util::new_empty_model;
use crate::DefinedNameEntry;
use crate::Model;

/// Less than any thread that evaluates has.
const SMALL_STACK: usize = 1024 * 1024;

fn on_small_stack<R: Send + 'static>(work: impl FnOnce() -> R + Send + 'static) -> R {
    let thread = std::thread::Builder::new()
        .stack_size(SMALL_STACK)
        .spawn(work);
    thread.unwrap().join().unwrap()
}

/// Formulas that nest: the first with `n` levels, what each comes to.
fn nested(n: usize) -> Vec<(String, &'static str)> {
    let around = |open: &str, inside: &str, close: &str| {
        format!("={}{inside}{}", open.repeat(n), close.repeat(n))
    };
    vec![
        (around("(", "$B$1", ")"), "5"),
        (around("-(", "$B$1", ")"), "5"),
        (around("IF(1,", "$B$1", ")"), "5"),
        (around("SUM(0,", "$B$1", ")"), "5"),
        (around("(\"\"&", "$B$1", ")"), "5"),
        (around("(1*(", "$B$1", "))"), "5"),
        (around("LET(a,1,", "$B$1", ")"), "5"),
        // These are written back with more parentheses than they came with
        (format!("=$B$1{}", "^1".repeat(n)), "5"),
        (around("1*1^-(", "$B$1", ")"), "1"),
        (around("LAMBDA(a,", "$B$1", ")(1)"), "5"),
    ]
}

/// Formulas with `n` operators one after another.
fn chained(n: usize) -> Vec<(String, String)> {
    let long = |text: &str| text.repeat(n);
    vec![
        (format!("=$B$1{}", long("+1")), (n + 5).to_string()),
        (format!("=$B$1{}", "-1+1".repeat(n / 2)), "5".to_string()),
        (format!("=$B$1{}", long("*1")), "5".to_string()),
        (format!("=LEN($B$1{})", long("&1")), (n + 1).to_string()),
        (
            format!("=N($B$1{})", long("=FALSE")),
            ((n + 1) % 2).to_string(),
        ),
        (
            format!("={}$B$1", long("-")),
            if n.is_multiple_of(2) { "5" } else { "-5" }.to_string(),
        ),
        (format!("=$B$1*0{}", long("%")), "0".to_string()),
    ]
}

fn put(model: &mut Model, formula: &str) {
    model._set("B1", "5");
    model._set("A1", formula);
    model.evaluate();
}

/// Everything that reads or writes the formula in A1: what the cell shows is
/// `shown` after each.
fn go_through(model: &mut Model<'_>, shown: &str) {
    let formula = model._get_formula("A1");
    // Back to text, in this language and another, and into a file and out of it
    model.set_language("de").unwrap();
    model.set_language("en").unwrap();
    assert!(model._get_formula("A1") == formula);
    let mut again = Model::from_bytes(&model.to_bytes(), "en").unwrap();
    again.evaluate();
    let start: String = formula.chars().take(40).collect();
    assert_eq!(again._get_text("A1"), shown, "{start}");
    assert!(again._get_formula("A1") == formula, "{start}");
    // What it refers to moves, and what it refers to by is renamed
    model.insert_columns(0, 2, 1).unwrap();
    model.insert_rows(0, 1, 1).unwrap();
    model.rename_sheet_by_index(0, "Goods").unwrap();
    model.evaluate();
    assert_eq!(model._get_text("A2"), shown);
    let name = |text: &str, formula: &str| DefinedNameEntry::new(text, formula);
    model.new_defined_name(name("rate", "=Goods!$A$2")).unwrap();
    model
        .update_defined_name("rate", None, name("tariff", "=Goods!$A$2"))
        .unwrap();
    let area = Area {
        sheet: 0,
        row: 1,
        column: 1,
        width: 4,
        height: 4,
    };
    let at = |row, column| CellReferenceIndex {
        sheet: 0,
        row,
        column,
    };
    let text = model._get_formula("A2");
    let moved = model
        .move_cell_value_to_area(&text, &at(2, 1), &at(8, 8), &area)
        .unwrap();
    assert!(moved.starts_with('='));
    model.extend_to(0, 2, 1, 3, 1).unwrap();
    model.evaluate();
    assert_eq!(model._get_text("A2"), shown);
    model._set("A2", "1");
    model.evaluate();
    assert_eq!(model._get_text("A2"), "1");
}

#[test]
fn a_formula_at_the_bound_works_in_every_way() {
    on_small_stack(|| {
        let deep = nested(120).into_iter().map(|(f, v)| (f, v.to_string()));
        for (formula, value) in deep.chain(chained(4000)) {
            let name: String = formula.chars().take(20).collect();
            let mut model = new_empty_model();
            put(&mut model, &formula);
            assert_eq!(model._get_text("A1"), value, "{name}");
            go_through(&mut model, &value);
        }
    });
}

#[test]
fn a_formula_goes_as_deep_as_the_bound() {
    on_small_stack(|| {
        for (n, text) in [(255, "5"), (256, "#ERROR!"), (257, "#ERROR!")] {
            let mut model = new_empty_model();
            put(
                &mut model,
                &format!("={}$B$1{}", "(".repeat(n), ")".repeat(n)),
            );
            assert_eq!(model._get_text("A1"), text, "{n}");
        }
        for (n, text) in [(4096, "4101"), (4097, "#ERROR!")] {
            let mut model = new_empty_model();
            put(&mut model, &format!("=$B$1{}", "+1".repeat(n)));
            assert_eq!(model._get_text("A1"), text, "{n}");
        }
    });
}

#[test]
fn a_formula_past_the_bound_is_an_error_in_its_cell_and_stays_as_typed() {
    on_small_stack(|| {
        let deep = nested(60_000).into_iter().map(|(f, _)| f);
        let long = chained(60_000).into_iter().map(|(f, _)| f);
        let arrays = format!("={}1{}", "{".repeat(60_000), "}".repeat(60_000));
        for formula in deep.chain(long).chain([arrays]) {
            let name: String = formula.chars().take(20).collect();
            let mut model = new_empty_model();
            put(&mut model, &formula);
            model._set("C1", "=B1+1");
            model.evaluate();
            assert_eq!(model._get_text("A1"), "#ERROR!", "{name}");
            assert_eq!(model._get_text("C1"), "6", "{name}");
            assert!(model._get_formula("A1") == formula, "{name}");

            // It is saved, and opens again
            let mut again = Model::from_bytes(&model.to_bytes(), "en").unwrap();
            again._set("B1", "7");
            again.evaluate();
            assert_eq!(again._get_text("A1"), "#ERROR!", "{name}");
            assert_eq!(again._get_text("C1"), "8", "{name}");
            assert!(again._get_formula("A1") == formula, "{name}");
            again.insert_rows(0, 1, 1).unwrap();
            again._set("A2", "=B2");
            again.evaluate();
            assert_eq!(again._get_text("A2"), "7", "{name}");
        }
    });
}

#[test]
fn levels_of_every_kind_add_up() {
    on_small_stack(|| {
        // Nested and long at once: a sum in each of the parentheses
        let mut formula = "$B$1".to_string();
        for _ in 0..200 {
            formula = format!("({formula}{})", "+1".repeat(20));
        }
        let mut model = new_empty_model();
        put(&mut model, &format!("={formula}"));
        assert_eq!(model._get_text("A1"), "4005");
        put(&mut model, &format!("=({formula}{})", "+1".repeat(200)));
        assert_eq!(model._get_text("A1"), "#ERROR!");
    });
}

#[test]
fn a_long_formula_reads_formulas_that_are_not_evaluated_yet() {
    on_small_stack(|| {
        let mut model = new_empty_model();
        let cells: Vec<String> = (1..=2000).map(|row| format!("C{row}")).collect();
        model._set("A1", &format!("={}", cells.join("+")));
        for row in 1..2000 {
            model._set(&format!("C{row}"), &format!("=C{}", row + 1));
        }
        model._set("C2000", "2");
        model.evaluate();
        assert_eq!(model._get_text("A1"), "4000");
    });
}

/// Where there is no other stack, a formula that needs one is an error, before
/// anything goes that deep, and one that does not is not.
#[test]
fn without_another_stack_a_deep_formula_is_an_error() {
    let saved = on_small_stack(|| {
        let mut model = new_empty_model();
        put(&mut model, &format!("=$B$1{}", "+1".repeat(4000)));
        assert_eq!(model._get_text("A1"), "4005");
        model.to_bytes()
    });
    for megabytes in [1, 2, 4] {
        let saved = saved.clone();
        let work = move || {
            NONE_TO_BE_HAD.set(true);
            let mut formulas: Vec<String> = nested(250).into_iter().map(|(f, _)| f).collect();
            formulas.extend(chained(4000).into_iter().map(|(f, _)| f));
            formulas.push("=LET(f,LAMBDA(g,n,IF(n=0,0,n+g(g,n-1))),f(f,1000))".to_string());
            for formula in formulas {
                let start: String = formula.chars().take(20).collect();
                let mut model = new_empty_model();
                put(&mut model, &formula);
                let text = model._get_text("A1");
                assert!(
                    ["#ERROR!", "#NUM!", "5", "1"].contains(&text.as_str()),
                    "{start} {text}"
                );
                model._set("C1", "=$B$1+1+1+1");
                model.insert_rows(0, 1, 1).unwrap();
                model.evaluate();
                assert_eq!(model._get_text("C2"), "8", "{start}");
            }
            let mut model = Model::from_bytes(&saved, "en").unwrap();
            model.evaluate();
            assert_eq!(model._get_text("A1"), "#ERROR!");
        };
        let thread = std::thread::Builder::new()
            .stack_size(megabytes * SMALL_STACK)
            .spawn(work);
        thread.unwrap().join().unwrap();
    }
}

/// A union of references counts toward the levels of a formula as the other
/// operators do: one of more areas than a formula has levels is an error.
#[test]
fn a_union_of_more_areas_than_the_bound_is_an_error() {
    let mut model = new_empty_model();
    model._set("B1", "5");
    model._set("A1", &format!("=SUM(($B$1{}))", ",$B$1".repeat(99)));
    model._set("A2", &format!("=SUM(($B$1{}))", ",$B$1".repeat(5000)));
    model.evaluate();
    assert_eq!(model._get_text("A1"), "500");
    assert_eq!(model._get_text("A2"), "#ERROR!");
}
