use std::num::NonZeroU32;
use std::process::ExitCode;

use grammar::detail::{Cited, Delivery};
use grammar::report::BranchName;
use grammar::spec_line::SpecLine;
use test_failure::{Drawn, Failed, Passed};

test_failure::round_trips! {
    read SpecLine => "spec: ([a-z0-9-]{1,8}#D[1-9][0-9]{0,5}( \\(part\\))?(, [a-z0-9-]{1,8}#D[1-9][0-9]{0,5}( \\(part\\))?){0,3})?";
    read Cited => "[a-z0-9-]{1,12}#D[1-9][0-9]{0,8}";
    read BranchName => "[a-z0-9][a-z0-9-]{0,8}(/[a-z0-9][a-z0-9-]{0,8}){1,3}";
}

#[test]
fn a_cited_project_is_lowercase_letters_digits_and_hyphens() -> Result<ExitCode, Failed> {
    let names = Drawn::of("[a-z0-9-]{1,12}");
    let misnames = Drawn::of("[a-z0-9-]{0,4}[A-Z #_.][a-z0-9-]{0,4}|");
    Passed::always(&Drawn::of((names, misnames, Drawn::<NonZeroU32>::any())), |(named, misnamed, detail)| {
        let cited = |project: &str| Cited::new(project, detail, Delivery::Complete).is_some();
        Passed::equal(&[cited(&named), cited(&misnamed)], &[true, false])
    })
}

#[test]
fn a_spec_line_renders_the_details_it_was_built_from() -> Result<ExitCode, Failed> {
    Passed::always(&Drawn::of((Drawn::of("[a-z0-9-]{1,12}"), Drawn::<NonZeroU32>::any())), |(project, detail)| {
        let cited = Cited::new(&project, detail, Delivery::Partial);
        let line = SpecLine::new(cited.into_iter().collect());
        Passed::equal(&line.to_string(), &format!("spec: {project}#D{detail} (part)"))
    })
}
