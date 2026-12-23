use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

use file_ports::Text;
use json_ports::{Decode, Encode, Json, JsonFailure};
use newtype::{Checked, Passed, Spelled, Stored, Wrapping};
use newtype_derive::{Arbitrary, CheckedDeserialize, Deserialize, Display, Newtype, Parsed, Serialize, Spelled};
use proptest::arbitrary::{Arbitrary as Generated, any};
use proptest::strategy::{BoxedStrategy, Strategy, ValueTree};
use proptest::test_runner::TestRunner;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the value is refused")]
struct Refusal;

#[derive(Newtype, Arbitrary, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Rounds(usize);

#[derive(Newtype, Arbitrary, Clone, Debug, PartialEq, Eq)]
struct Label {
    text: String,
}

#[derive(Newtype, Arbitrary, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Wrapper<Wrapped>(Wrapped);

#[derive(Newtype, Arbitrary, Serialize, CheckedDeserialize, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
struct Said(String);

#[derive(Newtype, Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
#[newtype(checked, strategy = 0u128..1000)]
struct Small(u128);

#[derive(Newtype, Arbitrary, Clone, Debug, PartialEq, Eq)]
#[newtype(checked, strategy = "[0-9a-f]{40}")]
struct Digest(String);

#[derive(Newtype, Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
#[newtype(strategy = Strategy::prop_map(0u32..100, |half| half * 2))]
struct Even(u32);

#[derive(Newtype, Arbitrary, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Edge(u8);

#[derive(Newtype, Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
struct Count(u32);

#[derive(Newtype, Arbitrary, Clone, Debug, PartialEq, Eq)]
struct Many<Item>(Vec<Item>);

#[derive(Newtype, Display, Clone, Copy, Debug)]
struct Shown(u32);

#[derive(Newtype, Display, Clone, Copy, Debug)]
struct Tagged<Tag>(Tag);

#[derive(Parsed, Newtype, Clone, Copy, Debug, PartialEq, Eq)]
struct Port(u16);

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
struct Spelt(&'static str);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Written(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the strategy drew no value for the type")]
struct Undrawn;

#[derive(Spelled, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Dot,
    Line,
    Box,
}

#[derive(Arbitrary, Clone, Debug, PartialEq, Eq)]
enum Shape<Mark> {
    Dot,
    Line(Mark),
    Box { wide: Edge, tall: Edge },
}

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
#[newtype(from = Span::ordered)]
struct Span {
    start: Edge,
    end: Edge,
}

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
#[newtype(checked, from = Ratio::try_new)]
struct Ratio {
    above: Edge,
    below: Edge,
}

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
#[newtype(generate = Parity::sampled)]
enum Parity {
    Odd(Count),
    Even(Count),
}

#[derive(Arbitrary, Debug)]
#[newtype(checked, from = Unbuildable::try_new)]
struct Unbuildable;

#[derive(Debug)]
struct Samples;

#[derive(Debug)]
struct Spelling;

impl Checked for Said {
    type Error = Refusal;

    fn checked(text: &Self::Inner) -> Result<Passed, Refusal> {
        text.chars().next().map(|_first| Passed).ok_or(Refusal)
    }
}

impl Checked for Small {
    type Error = Refusal;

    fn checked(number: &Self::Inner) -> Result<Passed, Refusal> {
        Some(number).filter(|candidate| **candidate < 1000).map(|_small| Passed).ok_or(Refusal)
    }
}

impl Checked for Digest {
    type Error = Refusal;

    fn checked(text: &Self::Inner) -> Result<Passed, Refusal> {
        Some(text).filter(|candidate| candidate.len() == 40).map(|_digest| Passed).ok_or(Refusal)
    }
}

impl FromStr for Port {
    type Err = Refusal;

    fn from_str(text: &str) -> Result<Port, Refusal> {
        text.parse().map(Port::new).map_err(|_unnumbered| Refusal)
    }
}

impl Span {
    fn ordered(one: Edge, other: Edge) -> Span {
        Span { start: one.min(other), end: one.max(other) }
    }
}

impl Ratio {
    const NOTHING: Edge = Edge::new(0);

    fn try_new(above: Edge, below: Edge) -> Result<Ratio, Refusal> {
        Some(Ratio { above, below }).filter(|ratio| ratio.below != Ratio::NOTHING).ok_or(Refusal)
    }
}

impl Parity {
    fn sampled() -> BoxedStrategy<Parity> {
        Strategy::boxed(Strategy::prop_map(any::<Count>(), Parity::from))
    }

    fn rebuilt(self) -> Parity {
        match self {
            Parity::Odd(number) | Parity::Even(number) => Parity::from(number),
        }
    }
}

impl From<Count> for Parity {
    fn from(number: Count) -> Parity {
        Some(number).filter(|candidate| candidate.taken().is_multiple_of(2)).map_or(Parity::Odd(number), Parity::Even)
    }
}

impl<Mark> Shape<Mark> {
    fn kind(&self) -> Kind {
        match self {
            Shape::Dot => Kind::Dot,
            Shape::Line(_marked) => Kind::Line,
            Shape::Box { .. } => Kind::Box,
        }
    }
}

impl Unbuildable {
    fn try_new() -> Result<Unbuildable, Refusal> {
        Err(Refusal)
    }
}

impl Samples {
    const CASES: usize = 32;

    fn of<Value: fmt::Debug>(strategy: &impl Strategy<Value = Value>) -> Result<Vec<Value>, Undrawn> {
        let mut runner = TestRunner::deterministic();
        let drawn = |_case| strategy.new_tree(&mut runner).map(|tree| tree.current()).map_err(|_refused| Undrawn);
        (0..Samples::CASES).map(drawn).collect()
    }

    fn any<Value: Generated + fmt::Debug>() -> Result<Vec<Value>, Undrawn> {
        Samples::of(&any::<Value>())
    }
}

impl Spelling {
    fn spelled<Value: Stored<Kind = Spelled>>(value: Value) -> Value {
        value
    }

    fn written<Value: Encode>(value: &Value) -> Result<Written, JsonFailure> {
        Json::Compact.written(value).map(|written| Written::new(written.to_string()))
    }

    fn read<Value: Decode>(text: Spelt) -> Result<Value, JsonFailure> {
        Json::read(&Text::from(text.taken()))
    }
}

#[test]
fn a_derived_newtype_wraps_what_it_holds_and_hands_it_back() {
    const THREE: Rounds = Rounds::new(3);
    assert_eq!(THREE.taken(), 3);
    assert_eq!(Label::new(String::from("said")).taken(), String::from("said"));
    assert_eq!(Wrapper::new(7u16).taken(), 7);
    assert_eq!(Said::try_new(String::from("a")).map(Said::taken), Ok(String::from("a")));
    assert_eq!(Said::try_new(String::new()), Err(Refusal));
}

#[test]
fn a_derived_serialize_and_deserialize_read_a_newtype_back_as_the_value_it_wraps() {
    let three = Written::new(String::from("3"));
    let seven = Written::new(String::from("7"));
    assert!(Spelling::written(&Rounds::new(3)).is_ok_and(|shown| shown == three));
    assert!(Spelling::read::<Rounds>(Spelt::new("3")).is_ok_and(|read| read == Rounds::new(3)));
    assert!(Spelling::written(&Wrapper::new(7u16)).is_ok_and(|shown| shown == seven));
    assert!(Spelling::read::<Wrapper<u16>>(Spelt::new("7")).is_ok_and(|read| read == Wrapper::new(7)));
}

#[test]
fn a_derived_checked_deserialize_reads_only_the_values_the_check_admits() {
    let said = Said::try_new(String::from("a"));
    let quoted = Written::new(String::from(r#""a""#));
    assert!(said.as_ref().map(Spelling::written).is_ok_and(|written| written.is_ok_and(|shown| shown == quoted)));
    assert!(Spelling::read::<Said>(Spelt::new(r#""a""#)).is_ok_and(|read| Ok(read) == said));
    assert!(Spelling::read::<Said>(Spelt::new(r#""""#)).is_err());
}

#[test]
fn a_derived_display_shows_a_newtype_as_the_value_it_wraps() {
    assert_eq!(Shown::new(7).to_string(), "7");
    assert_eq!(Tagged::new('a').to_string(), "a");
}

#[test]
fn a_derived_parsed_type_reads_from_the_text_its_own_parse_admits() {
    assert!(Spelling::read::<Port>(Spelt::new(r#""8080""#)).is_ok_and(|read| read == Port::new(8080)));
    assert!(Spelling::read::<Port>(Spelt::new(r#""none""#)).is_err());
}

#[test]
fn a_derived_spelled_type_is_stored_as_the_word_it_spells() {
    assert_eq!(Spelling::spelled(Kind::Dot), Kind::Dot);
    assert_eq!(Spelling::spelled(Kind::Line), Kind::Line);
    assert_eq!(Spelling::spelled(Kind::Box), Kind::Box);
}

#[test]
fn a_derived_arbitrary_generates_the_values_the_wrapped_type_generates() {
    let rounds = Samples::any::<Rounds>().map(|drawn| drawn.len());
    let labels = Samples::any::<Label>().map(|drawn| drawn.len());
    let wrapped = Samples::any::<Wrapper<u16>>().map(|drawn| drawn.len());
    let many = Samples::any::<Many<u8>>().map(|drawn| drawn.len());
    assert_eq!(rounds, Ok(Samples::CASES));
    assert_eq!(labels, Ok(Samples::CASES));
    assert_eq!(wrapped, Ok(Samples::CASES));
    assert_eq!(many, Ok(Samples::CASES));
}

#[test]
fn a_derived_arbitrary_obeys_the_check_and_the_strategy_the_newtype_names() {
    let checked = |word: &Said| Said::checked(&word.clone().taken()).is_ok();
    let said = Samples::any::<Said>().map(|drawn| drawn.iter().all(checked));
    let small = Samples::any::<Small>().map(|drawn| drawn.iter().all(|number| number.taken() < 1000));
    let digest = Samples::any::<Digest>().map(|drawn| drawn.iter().all(|text| text.clone().taken().len() == 40));
    let even = Samples::any::<Even>().map(|drawn| drawn.iter().all(|number| number.taken().is_multiple_of(2)));
    assert_eq!(said, Ok(true));
    assert_eq!(small, Ok(true));
    assert_eq!(digest, Ok(true));
    assert_eq!(even, Ok(true));
}

#[test]
fn a_derived_arbitrary_builds_a_struct_through_the_constructor_it_names() {
    let spans = Samples::any::<Span>().map(|drawn| drawn.iter().all(|span| span.start <= span.end));
    let ratios = Samples::any::<Ratio>().map(|drawn| drawn.iter().all(|ratio| ratio.below != Ratio::NOTHING));
    let parities = Samples::any::<Parity>().map(|drawn| drawn.iter().all(|parity| parity.rebuilt() == *parity));
    assert_eq!(spans, Ok(true));
    assert_eq!(ratios, Ok(true));
    assert_eq!(parities, Ok(true));
}

#[test]
fn a_derived_arbitrary_on_an_enum_generates_every_variant_and_refuses_what_cannot_be_built() {
    let kinds = Samples::any::<Shape<char>>().map(|drawn| drawn.iter().map(Shape::kind).collect::<BTreeSet<Kind>>());
    assert_eq!(kinds.map(|found| found.len()), Ok(3));
    assert!(Samples::any::<Unbuildable>().is_err());
}
