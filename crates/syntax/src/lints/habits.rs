use std::sync::Arc;

use crate::finding::{Finding, Found};
use crate::heard::{Looping, Place, Said, Utterance};
use crate::known::Known;
use crate::named::Named;
use crate::program::{Program, Speech};
use crate::rule::Rule;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct Habits;

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Aside {
    #[strum(to_string = "comment", message = "delete it and say the same in the names of the code")]
    Comment,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Unnamed<'said> {
    #[strum(to_string = "'{0}", message = "name the lifetime with a word that says what it borrows from")]
    Letter(&'said Named),
}

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Stated {
    #[strum(
        to_string = "if or match whose value is dropped",
        message = "let it produce the value the function returns"
    )]
    Dropped,
    #[strum(
        to_string = "if without else yields nothing",
        message = "use then_some, filter, or an else branch that produces the value"
    )]
    Unanswered,
    #[strum(to_string = "{0}", message = "drive an iterator with combinators")]
    Looped(Looping),
    #[strum(
        to_string = "assignment to a local",
        message = "build the value in one expression or give its type an updater method"
    )]
    Assigned,
    #[strum(
        to_string = "compound assignment to a local",
        message = "build the value in one expression or give its type an updater method"
    )]
    Compounded,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Erased {
    #[strum(
        to_string = "dyn trait object",
        message = "take a generic, return impl Trait, or list the known types in an enum"
    )]
    Object,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Buried {
    #[strum(
        to_string = "an item is declared inside a body",
        message = "declare it in the module, where the graph reads it"
    )]
    Item,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Apart {
    #[strum(
        to_string = "code compiled only under a condition",
        message = "compile it always, so every reader sees the same code"
    )]
    Conditional,
    #[strum(
        to_string = "an item hidden from the documentation",
        message = "document it as real API, or make it private"
    )]
    Hidden,
    #[strum(
        to_string = "a module read from a path its name does not say",
        message = "place the module where its name says"
    )]
    Relocated,
    #[strum(
        to_string = "a test outside the tests directory",
        message = "move it to the package's tests directory and call the public API from there"
    )]
    Tested,
}

impl Habits {
    pub(crate) fn judged(program: &Program, _: &[Arc<Package>]) -> Vec<Finding> {
        let speeches = program.bodies.iter();
        speeches.flat_map(|speech| speech.said.iter().filter_map(|heard| speech.judged(heard))).collect()
    }
}

impl Speech {
    fn judged(&self, heard: &Utterance) -> Option<Finding> {
        let Utterance { said, line } = heard;
        let (rule, found): (Rule, Found) = match said {
            Said::Commented => (Rule::NoComments, line.found(&Aside::Comment)),
            Said::Lifetime(name) => {
                let letter = Some(name).filter(|word| word.as_ref().chars().nth(1).is_none())?;
                (Rule::NamedLifetimes, line.found(&Unnamed::Letter(letter)))
            }
            Said::Dropped => (Rule::ExpressionFlow, line.found(&Stated::Dropped)),
            Said::Unanswered => (Rule::ExpressionFlow, line.found(&Stated::Unanswered)),
            Said::Looped(looping) => (Rule::ExpressionFlow, line.found(&Stated::Looped(*looping))),
            Said::Assigned => (Rule::ExpressionFlow, line.found(&Stated::Assigned)),
            Said::Compounded => (Rule::ExpressionFlow, line.found(&Stated::Compounded)),
            Said::Erased => (Rule::NoDyn, line.found(&Erased::Object)),
            Said::Nested => (Rule::HiddenTypes, line.found(&Buried::Item)),
            Said::Attributed(known) => (Rule::OneBuild, line.found(&Apart::of(*known, self.filing.place)?)),
        };
        Some(found.in_file(rule, &self.filing.path))
    }
}

impl Apart {
    fn of(known: Known, place: Place) -> Option<Apart> {
        match (known, place) {
            (Known::Cfg | Known::CfgAttr, _) => Some(Apart::Conditional),
            (Known::Test | Known::Rstest | Known::TestCase, Place::Shipped) => Some(Apart::Tested),
            (Known::Path, _) => Some(Apart::Relocated),
            (Known::Hidden, _) => Some(Apart::Hidden),
            _built => None,
        }
    }
}
