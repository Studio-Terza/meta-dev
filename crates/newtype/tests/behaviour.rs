use std::collections::BTreeSet;
use std::process::ExitCode;

use invariants::{Ignoring, ignored};
use newtype::Arbitrary;
use newtype::{Checked, CheckedDeserialize, Deserialize, Display, Newtype, Serialize, Wrapping};
use test_failure::{Drawn, Failed, Passed};

ignored! {
    enum Ignored {
        Unserialised => "a value that fails to write or read as JSON is None, which the law compares",
        Refused => "a text the check or parse refuses is the None the law expects",
    }
}

#[derive(Newtype, Arbitrary, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Rounds(usize);

#[derive(Newtype, Arbitrary, Clone, Debug, PartialEq, Eq)]
struct Label {
    text: String,
}

#[derive(Newtype, Arbitrary, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Wrapper<Wrapped>(Wrapped);

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the text is empty")]
struct Empty;

#[derive(Newtype, Arbitrary, Serialize, CheckedDeserialize, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
struct Word(String);

impl Checked for Word {
    type Error = Empty;

    fn checked(text: &String) -> Result<&String, Empty> {
        text.chars().next().map(|_| text).ok_or(Empty)
    }
}

#[derive(Newtype, Arbitrary, Clone, Debug, PartialEq, Eq)]
#[newtype(checked, strategy = 0u128..1000)]
struct Small(u128);

impl Checked for Small {
    type Error = Empty;

    fn checked(number: &u128) -> Result<&u128, Empty> {
        Some(number).filter(|candidate| **candidate < 1000).ok_or(Empty)
    }
}

#[derive(Newtype, Arbitrary, Clone, Debug, PartialEq, Eq)]
#[newtype(checked, strategy = "[0-9a-f]{40}")]
struct Digest(String);

impl Checked for Digest {
    type Error = Empty;

    fn checked(text: &String) -> Result<&String, Empty> {
        Some(text).filter(|candidate| candidate.len() == 40).ok_or(Empty)
    }
}

#[derive(Newtype, Arbitrary, Clone, Debug, PartialEq, Eq)]
#[newtype(strategy = Drawn::of(0u32..100).mapped(|half| half * 2))]
struct Even(u32);

#[derive(Newtype, Arbitrary, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Edge(u8);

#[derive(Newtype, Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
struct Tall(u16);

#[derive(Newtype, Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
struct Count(u32);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Encoded(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Dot,
    Line,
    Box,
}

#[derive(Newtype, Arbitrary, Clone, Debug, PartialEq, Eq)]
struct Many<Item>(Vec<Item>);

#[derive(Newtype, Display)]
struct Shown(u32);

#[derive(Newtype, Display)]
struct Tagged<Tag>(Tag);

#[derive(Arbitrary, Clone, Debug, PartialEq, Eq)]
enum Shape<Mark> {
    Dot,
    Line(Mark),
    Box { wide: Edge, tall: Tall },
}

impl<Mark> Shape<Mark> {
    fn kind(&self) -> Kind {
        match self {
            Shape::Dot => Kind::Dot,
            Shape::Line(_) => Kind::Line,
            Shape::Box { .. } => Kind::Box,
        }
    }
}

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
#[newtype(from = Span::ordered)]
struct Span {
    start: Edge,
    end: Edge,
}

impl Span {
    fn ordered(one: Edge, other: Edge) -> Span {
        Span { start: one.min(other), end: one.max(other) }
    }
}

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
#[newtype(checked, from = Ratio::try_new)]
struct Ratio {
    above: Edge,
    below: Edge,
}

impl Ratio {
    const NOTHING: Edge = Edge::new(0);

    fn try_new(above: Edge, below: Edge) -> Result<Ratio, Empty> {
        Some(Ratio { above, below }).filter(|ratio| ratio.below != Ratio::NOTHING).ok_or(Empty)
    }
}

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
#[newtype(generate = Parity::sampled)]
enum Parity {
    Odd(Count),
    Even(Count),
}

impl Parity {
    fn sampled() -> Drawn<Parity> {
        Drawn::<Count>::any().mapped(Parity::from)
    }

    fn number(self) -> Count {
        match self {
            Parity::Odd(number) | Parity::Even(number) => number,
        }
    }
}

impl From<Count> for Parity {
    fn from(number: Count) -> Parity {
        Some(number).filter(|candidate| candidate.inner().is_multiple_of(2)).map_or(Parity::Odd(number), Parity::Even)
    }
}

#[derive(Arbitrary, Debug)]
#[newtype(checked, from = Refused::try_new)]
struct Refused;

impl Refused {
    fn try_new() -> Result<Refused, Empty> {
        Err(Empty)
    }
}

struct Pairs;

struct Coding;

impl Coding {
    fn written<Written: json_ports::Encode>(value: &Written) -> Option<Encoded> {
        json_ports::Json::Compact.written(value).ignoring(Ignored::Unserialised).map(Encoded)
    }

    fn read<Read: json_ports::Decode>(text: Option<Encoded>) -> Option<Read> {
        text.and_then(|json| json_ports::Json::read(&json.0).ignoring(Ignored::Unserialised))
    }

    fn word(label: &Label) -> Option<Word> {
        Coding::read(Coding::written(&Wrapper::new(label.inner().clone())))
    }

    fn built(label: Label) -> Result<Label, Empty> {
        Word::try_new(label.into_inner()).map(|word| Label::new(word.into_inner()))
    }
}

impl Pairs {
    const THREE: Rounds = Rounds::new(3);
    const NONE: Rounds = Rounds::new(0);
}

#[test]
fn newtypes_keep_write_count_and_generate_what_they_hold() -> Result<ExitCode, Failed> {
    let held = Drawn::of((
        Drawn::<usize>::any(),
        Drawn::<String>::any(),
        Drawn::<u8>::any(),
        Drawn::<Rounds>::any(),
        Drawn::<Word>::any(),
        Drawn::<Wrapper<u16>>::any(),
    ));
    let kept = Passed::always(&held, |(number, text, byte, rounds, word, wrapper)| {
        let built = Word::try_new(text.clone()).ignoring(Ignored::Refused);
        let read = built.as_ref().and_then(|made| Coding::read::<Word>(Coding::written(made)));
        Passed::all([
            Passed::equal(
                &(
                    Rounds::new(number).into_inner(),
                    Label::new(text.clone()).into_inner(),
                    Wrapper::new(byte).into_inner(),
                ),
                &(number, text.clone(), byte),
            ),
            Passed::equal(&Coding::read::<Rounds>(Coding::written(&rounds)), &Some(rounds)),
            Passed::equal(&Coding::read::<Wrapper<u16>>(Coding::written(&wrapper)), &Some(wrapper)),
            Passed::equal(&Coding::read::<Word>(Coding::written(&word)), &Some(word.clone())),
            Passed::equal(&Word::checked(&word.into_inner()).is_ok(), &true),
            Passed::equal(&[Coding::word(&Label::new(text)), read], &[built.clone(), built]),
            Passed::equal(&Coding::written(&Rounds::new(number)), &Some(Encoded::new(number.to_string()))),
        ])
    });
    let generated =
        Drawn::of((Drawn::<Small>::any(), Drawn::<Digest>::any(), Drawn::<Even>::any(), Drawn::<Many<u8>>::any()));
    let shaped = Passed::always(&generated, |(small, digest, even, many)| {
        Passed::equal(
            &(
                Small::checked(&small.into_inner()).is_ok(),
                Digest::checked(&digest.into_inner()).is_ok(),
                even.into_inner().is_multiple_of(2),
                Many::new(many.clone().into_inner()),
            ),
            &(true, true, true, many),
        )
    });
    Passed::all([kept, shaped])
}

#[test]
fn displays_constructors_and_generators_hold_their_shape() -> Result<ExitCode, Failed> {
    let held = Drawn::of((
        Drawn::<u32>::any(),
        Drawn::<char>::any(),
        Drawn::<Span>::any(),
        Drawn::<Ratio>::any(),
        Drawn::<Parity>::any(),
    ));
    Passed::always(&held, |(number, tag, span, ratio, parity)| {
        Passed::all([
            Passed::equal(&Shown::new(number).to_string().parse::<u32>().ignoring(Ignored::Refused), &Some(number)),
            Passed::equal(&Tagged::new(tag).to_string(), &tag.to_string()),
            Passed::equal(&(span.start <= span.end), &true),
            Passed::equal(&Ratio::try_new(ratio.above, ratio.below), &Ok(ratio)),
            Passed::equal(&Parity::from(parity.number()), &parity),
        ])
    })
}

#[test]
fn a_check_decides_what_is_built() {
    assert_eq!(Coding::built(Label::new(String::from("a"))), Ok(Label::new(String::from("a"))));
    assert_eq!(Coding::built(Label::new(String::new())), Err(Empty));
}

#[test]
fn derived_checked_generators_stay_under_the_rejection_bound() -> Result<ExitCode, Failed> {
    Passed::all([
        Passed::always(&Drawn::<Word>::any(), |word| Passed::found(Some(word))),
        Passed::always(&Drawn::<Small>::any(), |small| Passed::found(Some(small))),
        Passed::always(&Drawn::<Digest>::any(), |digest| Passed::found(Some(digest))),
    ])
}

#[test]
fn derived_constructors_build_constants() {
    assert_eq!((Pairs::THREE.into_inner(), Pairs::NONE.into_inner()), (3, 0));
}

#[test]
fn an_enum_generates_every_variant() -> Result<ExitCode, Failed> {
    let kinds: BTreeSet<Kind> = Drawn::<Shape<char>>::any().samples()?.into_iter().map(|shape| shape.kind()).collect();
    Passed::equal(&kinds, &BTreeSet::from([Kind::Box, Kind::Dot, Kind::Line]))
}

#[test]
fn a_constructor_that_refuses_everything_aborts_generation() -> Result<ExitCode, Failed> {
    let refused = Passed::always(&Drawn::<Refused>::any(), |refused| Passed::found(Some(refused)));
    Passed::equal(&refused.is_err(), &true)
}
