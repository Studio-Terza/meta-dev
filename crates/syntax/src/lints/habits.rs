use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::Text;
use graph::{
    Item, Kind, Known, Literal, Looping, Named, Place, Program, Said, Seen, Speech, Standard, Trim, Utterance,
};
use variant_ports::Enumerated;
use workspace::{Charter, Package};

use crate::finding::Finding;
use crate::rule::Rule;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Habits<'held> {
    speech: &'held Speech,
    charter: Charter,
}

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

impl<'held> Habits<'held> {
    pub(crate) fn judged(program: &'held Program, packages: &[Arc<Package>]) -> Vec<Finding> {
        let known: BTreeMap<&Item, Charter> =
            packages.iter().map(|package| (&package.krate, package.charter())).collect();
        let primitive = Standard::every().into_iter().filter(|held| held.seen() == Seen::Primitive);
        let primitives: BTreeSet<Item> = primitive.map(|held| held.item(Kind::Type)).collect();
        let speeches = program.bodies.iter().flat_map(|speech| {
            let charter = known.get(&speech.filing.krate).copied().unwrap_or(Charter::Plain);
            let habits = Habits { speech, charter };
            let said = speech.said.iter().filter_map(move |heard| habits.found(heard));
            said.chain(habits.primitive(&primitives))
        });
        speeches.collect()
    }

    fn primitive(self, primitives: &BTreeSet<Item>) -> Vec<Finding> {
        let Habits { speech, charter } = self;
        let judged = match (speech.filing.place, charter) {
            (Place::Shipped, Charter::Plain) => speech.claims.as_slice(),
            (Place::Shipped, Charter::Port) | (Place::Tests, _) => &[],
        };
        let named = judged.iter().filter_map(|claim| {
            let held = primitives.get(&claim.object.trimmed(Trim::Declared))?;
            let spoken = Spoken::Primitive { held: Text::from(held) };
            Some(Rule::WrittenLeaves.found(&speech.filing.path, claim.line, &spoken))
        });
        named.collect()
    }

    fn found(self, heard: &Utterance) -> Option<Finding> {
        let filing = &self.speech.filing;
        let (path, place, line) = (&filing.path, filing.place, heard.line);
        let stated = |stated: Stated| Rule::ExpressionFlow.found(path, line, &stated);
        match &heard.said {
            Said::Commented => Some(Rule::NoComments.found(path, line, &Aside::Comment)),
            Said::Lettered(name) => Some(Rule::NamedLifetimes.found(path, line, &Unnamed::Letter(name))),
            Said::Dropped => Some(stated(Stated::Dropped)),
            Said::Unanswered => Some(stated(Stated::Unanswered)),
            Said::Looped(looping) => Some(stated(Stated::Looped(*looping))),
            Said::Assigned => Some(stated(Stated::Assigned)),
            Said::Compounded => Some(stated(Stated::Compounded)),
            Said::Erased => Some(Rule::NoDyn.found(path, line, &Erased::Object)),
            Said::Nested => Some(Rule::HiddenTypes.found(path, line, &Buried::Item)),
            Said::Attributed(known) => Apart::of(*known, place).map(|apart| Rule::OneBuild.found(path, line, &apart)),
            Said::Wrote(literal) => {
                let wrote = Wrote::of(*literal, self.charter, place);
                wrote.map(|written| Rule::WrittenLeaves.found(path, line, &written))
            }
        }
    }
}

impl Wrote {
    fn of(literal: Literal, charter: Charter, place: Place) -> Option<Wrote> {
        match (place, charter, literal) {
            (Place::Shipped, _, Literal::Constant) => Some(Wrote::Constant),
            (Place::Shipped, Charter::Plain, Literal::Flag) => Some(Wrote::Flag),
            (Place::Shipped, Charter::Plain, Literal::Number) => Some(Wrote::Number),
            (Place::Shipped, Charter::Plain, Literal::Text) => Some(Wrote::Text),
            (Place::Shipped, Charter::Port, Literal::Flag | Literal::Number | Literal::Text) | (Place::Tests, _, _) => {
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
