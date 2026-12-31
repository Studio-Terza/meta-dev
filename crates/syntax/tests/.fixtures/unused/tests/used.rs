use std::process::ExitCode;

use helper::Helped;
use unused::Whole;

#[test]
fn a_test_uses_what_no_source_does() -> ExitCode {
    let _held = (Helped::asked(), Whole::tested());
    ExitCode::SUCCESS
}
