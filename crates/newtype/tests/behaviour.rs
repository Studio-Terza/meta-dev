use std::collections::BTreeSet;

use invariants::{Ignoring, ignored};
use newtype::Arbitrary;
use newtype::{Checked, CheckedDeserialize, Deserialize, Display, Newtype, Serialize, Wrapping};
use proptest::prelude::{any, prop_assert, prop_assert_eq, proptest};
use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::{Config, RngSeed, TestError, TestRunner};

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
#[newtype(strategy = proptest::strategy::Strategy::prop_map(0u32..100, |half| half * 2))]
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
    fn sampled() -> impl proptest::strategy::Strategy<Value = Parity> {
        proptest::strategy::Strategy::prop_map(any::<Count>(), Parity::from)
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

proptest! {
    #![proptest_config(Config { failure_persistence: None, rng_seed: RngSeed::Fixed(0), ..Config::default() })]
    #[test]
    fn newtypes_keep_write_count_and_generate_what_they_hold(number in any::<usize>(), text in any::<String>(), byte in any::<u8>(), rounds in any::<Rounds>(), word in any::<Word>(), wrapper in any::<Wrapper<u16>>(), small in any::<Small>(), digest in any::<Digest>(), even in any::<Even>(), many in any::<Many<u8>>()) {
        prop_assert_eq!((Rounds::new(number).into_inner(), Label::new(text.clone()).into_inner(), Wrapper::new(byte).into_inner()), (number, text.clone(), byte));
        prop_assert_eq!(Coding::read::<Rounds>(Coding::written(&rounds)), Some(rounds));
        prop_assert_eq!(Coding::read::<Wrapper<u16>>(Coding::written(&wrapper)), Some(wrapper));
        prop_assert_eq!(Coding::read::<Word>(Coding::written(&word)), Some(word.clone()));
        prop_assert!(Word::checked(&word.into_inner()).is_ok());
        let built = Word::try_new(text.clone()).ignoring(Ignored::Refused);
        let read = built.as_ref().and_then(|made| Coding::read::<Word>(Coding::written(made)));
        prop_assert_eq!([Coding::word(&Label::new(text)), read], [built.clone(), built]);
        prop_assert_eq!(Coding::written(&Rounds::new(number)), Some(Encoded::new(number.to_string())));
        prop_assert!(Small::checked(&small.into_inner()).is_ok());
        prop_assert!(Digest::checked(&digest.into_inner()).is_ok());
        prop_assert!(even.into_inner().is_multiple_of(2));
        prop_assert_eq!(Many::new(many.clone().into_inner()), many);
    }

    #[test]
    fn displays_constructors_and_generators_hold_their_shape(number in any::<u32>(), tag in any::<char>(), span in any::<Span>(), ratio in any::<Ratio>(), parity in any::<Parity>()) {
        prop_assert_eq!(Shown::new(number).to_string().parse::<u32>().ignoring(Ignored::Refused), Some(number));
        prop_assert_eq!(Tagged::new(tag).to_string(), tag.to_string());
        prop_assert!(span.start <= span.end);
        prop_assert_eq!(Ratio::try_new(ratio.above, ratio.below), Ok(ratio));
        prop_assert_eq!(Parity::from(parity.number()), parity);
    }
}

#[test]
fn a_check_decides_what_is_built() {
    assert_eq!(Coding::built(Label::new(String::from("a"))), Ok(Label::new(String::from("a"))));
    assert_eq!(Coding::built(Label::new(String::new())), Err(Empty));
}

#[test]
fn derived_checked_generators_stay_under_the_rejection_bound() {
    let bounded = || {
        let config = Config { failure_persistence: None, rng_seed: RngSeed::Fixed(0), ..Config::default() };
        TestRunner::new(Config { max_local_rejects: config.cases, ..config })
    };
    assert!(bounded().run(&any::<Word>(), |_| Ok(())).is_ok());
    assert!(bounded().run(&any::<Small>(), |_| Ok(())).is_ok());
    assert!(bounded().run(&any::<Digest>(), |_| Ok(())).is_ok());
}

#[test]
fn derived_constructors_build_constants() {
    assert_eq!((Pairs::THREE.into_inner(), Pairs::NONE.into_inner()), (3, 0));
}

#[test]
fn an_enum_generates_every_variant() {
    let mut runner = TestRunner::deterministic();
    let kinds: BTreeSet<Kind> =
        (0..64_u8).flat_map(|_| any::<Shape<char>>().new_tree(&mut runner)).map(|tree| tree.current().kind()).collect();
    assert_eq!(kinds, BTreeSet::from([Kind::Box, Kind::Dot, Kind::Line]));
}

#[test]
fn a_constructor_that_refuses_everything_aborts_generation() {
    let refused = TestRunner::deterministic().run(&any::<Refused>(), |_| Ok(()));
    assert!(matches!(refused, Err(TestError::Abort(_))));
}
