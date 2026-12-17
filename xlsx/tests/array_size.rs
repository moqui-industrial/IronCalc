#![allow(clippy::unwrap_used)]

use ironcalc::base::Model;

/// The bound as it is outside of the tests of the engine: 64 whole columns are
/// read into an array, and more are an error before anything is read.
#[test]
fn more_than_64_whole_columns_are_not_read_into_an_array() {
    let mut model = Model::new_empty("size", "en", "UTC", "en").unwrap();
    model.set_user_input(0, 1, 100, "3".to_string()).unwrap();
    for (row, formula) in [
        "=SUM((A1:BM1048576=1)*(A1:BM1048576=2))",
        "=SUM((A1:IV1048576=1)*(A1:IV1048576=2))",
        "=ROWS(VSTACK(CV1,SEQUENCE(1000000,1)*SEQUENCE(1,68)))",
    ]
    .iter()
    .enumerate()
    {
        let row = row as i32 + 1;
        model
            .set_user_input(0, row, 80, formula.to_string())
            .unwrap();
        model.evaluate();
        let shown = model.get_formatted_cell_value(0, row, 80).unwrap();
        assert_eq!(shown, "#ERROR!", "{formula}");
    }
    let formula = "=SUM(IFERROR(CV:CW*1,0))";
    model.set_user_input(0, 9, 80, formula.to_string()).unwrap();
    model.evaluate();
    assert_eq!(model.get_formatted_cell_value(0, 9, 80).unwrap(), "3");
}
