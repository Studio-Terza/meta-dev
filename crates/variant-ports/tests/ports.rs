use std::process::ExitCode;

use test_failure::{Failed, Passed};
use variant_ports::{Enumerated, Meaning, Named};

#[derive(strum::EnumString, strum::EnumMessage, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "kebab-case")]
enum Verb {
    #[strum(message = "it reads")]
    Looks,
    #[strum(serialize = "writes", serialize = "edits")]
    Changes,
    Waits,
}

#[test]
fn a_word_names_the_variant_spelled_as_it_is_and_no_variant_for_any_other_word() -> Result<ExitCode, Failed> {
    let named = ["looks", "writes", "edits", "waits"].map(Verb::named);
    Passed::all([
        Passed::equal(&named, &[Some(Verb::Looks), Some(Verb::Changes), Some(Verb::Changes), Some(Verb::Waits)]),
        Passed::equal(&Verb::named("Looks"), &None),
        Passed::equal(&Verb::named("changes"), &None),
        Passed::equal(&Verb::named(""), &None),
    ])
}

#[test]
fn an_enum_lists_its_variants_and_each_says_what_it_means() -> Result<ExitCode, Failed> {
    let meanings: Vec<&'static str> = Verb::VARIANTS.iter().map(Meaning::meaning).collect();
    Passed::equal(&(Verb::VARIANTS.len(), meanings), &(3, vec!["it reads", "", ""]))
}
