use std::process::ExitCode;

use expand::store::Entry;
use test_failure::{Failed, Passed};

const COLUMNS: &str = r#"{"describe": {"columns": [{"name": "a", "type_info": "Text"}, {"name": "b", "type_info": "Integer"}, {"name": "c", "type_info": "Null"}], "parameters": {"Right": 0}, "nullable": [true, false]}}"#;
const TWO_PARAMETERS: &str = r#"{"describe": {"columns": [], "parameters": {"Right": 2}, "nullable": []}}"#;

#[test]
fn a_cached_query_binds_only_what_it_takes_and_describes_its_columns() -> Result<ExitCode, Failed> {
    let entry: Entry<String> = serde_json::from_str(TWO_PARAMETERS)?;
    let refused = [1, 2, 3].map(|given| entry.bound(given).map_err(|refusal| refusal.to_string()));
    let unbound = |given: usize| Err(format!("the query takes 2 parameters but {given} are bound"));
    assert_eq!(refused, [unbound(1), Ok(2), unbound(3)]);
    let described: Entry<String> = serde_json::from_str(COLUMNS)?;
    let columns: Vec<String> = described
        .columns()
        .iter()
        .map(|column| {
            format!("{} {:?} {:?}", column.as_ref(), column.storage().spelled(), column.nullable().possible())
        })
        .collect();
    Passed::equal(
        columns.iter().map(String::as_str).collect::<Vec<&str>>().as_slice(),
        &["a Some(\"::std::string::String\") Some(Possible)", "b Some(\"i64\") None", "c None Some(Possible)"],
    )
}
