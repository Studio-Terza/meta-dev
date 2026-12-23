use std::collections::BTreeMap;
use std::sync::Arc;

use claims::{Claim, Item, Kind, Known, Looping, Mark, Named, Place, Said, Seen, Standard, Trim, Utterance};
use graph::{Program, Speech};
use variant_ports::Enumerated;
use workspace::Package;

use crate::boundary::{Boundary, Side};
use crate::finding::Finding;
use crate::rule::Rule;

#[derive(Debug)]
pub(crate) struct Habits<'held> {
    program: &'held Program,
    boundary: Boundary<'held>,
    primitives: BTreeMap<Item, Standard>,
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
    #[strum(
        to_string = "an attribute silences a check",
        message = "delete it and fix what the check finds, or change the check for all code"
    )]
    Excused,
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
    #[strum(
        to_string = "{0} is named in code",
        message = "ask one of our own types for what is needed, or move the code into the newtype that wraps the primitive"
    )]
    Named(Standard),
}

impl<'held> Habits<'held> {
    pub(crate) fn judged(program: &'held Program, packages: &'held [Arc<Package>]) -> Vec<Finding> {
        let primitive = Standard::every().into_iter().filter(|held| held.seen() == Seen::Primitive);
        let habits = Habits {
            program,
            boundary: Boundary::of(&program.graph, packages),
            primitives: primitive.map(|held| (held.item(Kind::Type), held)).collect(),
        };
        let speeches = program.bodies.iter().flat_map(|speech| {
            let said = speech.said.iter().filter_map(|heard| Habits::found(speech, heard));
            said.chain(speech.claims.iter().filter_map(|claim| habits.primitive(speech, claim)))
                .collect::<Vec<Finding>>()
        });
        speeches.collect()
    }

    fn primitive(&self, speech: &Speech, claim: &Claim) -> Option<Finding> {
        let held = self.primitives.get(&claim.object.trimmed(Trim::Declared))?;
        let speaker = self.program.graph.numbered(&claim.subject);
        let side = speaker.map_or(Side::Own, |above| self.boundary.spoken(above, &speech.filing.krate));
        let wrote = match (claim.object.mark(), held) {
            (Some(Mark::Written), Standard::Flag) => Wrote::Flag,
            (Some(Mark::Written), Standard::Str | Standard::Char) => Wrote::Text,
            (Some(Mark::Written), _number) => Wrote::Number,
            _named => Wrote::Named(*held),
        };
        (side == Side::Own).then(|| Rule::WrittenLeaves.found(&speech.filing.path, claim.line, &wrote))
    }

    fn found(speech: &Speech, heard: &Utterance) -> Option<Finding> {
        let filing = &speech.filing;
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
            Said::Attributed(known) => Apart::of(*known, place).map(|apart| apart.rule().found(path, line, &apart)),
            Said::Constant => Some(Rule::WrittenLeaves.found(path, line, &Wrote::Constant)),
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
            (Known::Allow | Known::Expect | Known::Skip, _) => Some(Apart::Excused),
            _built => None,
        }
    }

    fn rule(self) -> Rule {
        match self {
            Apart::Conditional | Apart::Hidden | Apart::Relocated | Apart::Tested => Rule::OneBuild,
            Apart::Excused => Rule::NoExcuses,
        }
    }
}
