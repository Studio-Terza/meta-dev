use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::Text;
use variant_ports::Enumerated;

use crate::claims::{Item, Kind, Trim};
use crate::finding::{Finding, Found};
use crate::heard::{Looping, Place, Said, Utterance};
use crate::known::Known;
use crate::model::Written;
use crate::named::Named;
use crate::program::{Program, Speech};
use crate::rule::Rule;
use crate::standard::{Seen, Standard};
use crate::workspace::{Charter, Package};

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

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Wrote {
    #[strum(
        to_string = "a constant is written by hand",
        message = "name each instance as an enum variant, derive a table, and read a number from a typed config through a port"
    )]
    Constant,
    #[strum(to_string = "a truth value is written in code", message = "say what was found with a variant of an enum")]
    Flag,
    #[strum(
        to_string = "a number is written in code",
        message = "ask the type that holds the number for what it means, or read it from a typed config through a port"
    )]
    Number,
    #[strum(
        to_string = "a string is written in code",
        message = "name what it says as an enum variant and let a derive attribute spell it"
    )]
    Text,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Spoken {
    #[strum(
        to_string = "{held} is named in code",
        message = "ask one of our own types for what is needed, or move the code into the port that owns the primitive"
    )]
    Primitive { held: Text },
}

impl Habits {
    pub(crate) fn judged(program: &Program, packages: &[Arc<Package>]) -> Vec<Finding> {
        let known: BTreeMap<&Item, Charter> =
            packages.iter().map(|package| (&package.krate, package.charter())).collect();
        let primitive = Standard::every().into_iter().filter(|held| held.seen() == Seen::Primitive);
        let primitives: BTreeSet<Item> = primitive.map(|held| held.item(Kind::Type)).collect();
        let speeches = program.bodies.iter().flat_map(|speech| {
            let charter = known.get(&speech.filing.krate).copied().unwrap_or(Charter::Plain);
            let said = speech.said.iter().filter_map(move |heard| speech.judged(charter, heard));
            said.chain(speech.primitive(charter, &primitives))
        });
        speeches.collect()
    }
}

impl Speech {
    fn primitive(&self, charter: Charter, primitives: &BTreeSet<Item>) -> Vec<Finding> {
        let judged = match (self.filing.place, charter) {
            (Place::Shipped, Charter::Plain) => self.claims.as_slice(),
            (Place::Shipped, Charter::Port) | (Place::Tests, _) => &[],
        };
        let named = judged.iter().filter_map(|claim| {
            let held = primitives.get(&claim.object.trimmed(Trim::Declared))?;
            Some(claim.line.found(&Spoken::Primitive { held: Text::from(held) }))
        });
        named.map(|found| found.in_file(Rule::WrittenLeaves, &self.filing.path)).collect()
    }

    fn judged(&self, charter: Charter, heard: &Utterance) -> Option<Finding> {
        let place = self.filing.place;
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
            Said::Attributed(known) => (Rule::OneBuild, line.found(&Apart::of(*known, place)?)),
            Said::Wrote(written) => (Rule::WrittenLeaves, line.found(&Wrote::of(*written, charter, place)?)),
        };
        Some(found.in_file(rule, &self.filing.path))
    }
}

impl Wrote {
    fn of(written: Written, charter: Charter, place: Place) -> Option<Wrote> {
        match (place, charter, written) {
            (Place::Shipped, _, Written::Constant) => Some(Wrote::Constant),
            (Place::Shipped, Charter::Plain, Written::Flag) => Some(Wrote::Flag),
            (Place::Shipped, Charter::Plain, Written::Number) => Some(Wrote::Number),
            (Place::Shipped, Charter::Plain, Written::Text) => Some(Wrote::Text),
            (Place::Shipped, Charter::Port, Written::Flag | Written::Number | Written::Text) | (Place::Tests, _, _) => {
                None
            }
        }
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
