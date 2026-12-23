use std::collections::BTreeSet;
use std::str::FromStr;

use file_ports::Text;
use json_ports::{Decode, Encode, Json, JsonFailure};
use newtype::{Checked, Spelled, Stored, Wrapping};
use newtype_derive::{
    Arbitrary, CheckedDeserialize, Deserialize, Display, Measure, Newtype, Parsed, Serialize, Spelled,
};
use pipeline::Measure;
use proptest::arbitrary::{Arbitrary, any};
use proptest::collection::vec;
use proptest::strategy::{BoxedStrategy, Strategy, ValueTree};
use proptest::test_runner::{Reason, TestRunner};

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

#[derive(Newtype, Arbitrary, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Edge(u8);

#[derive(Newtype, Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
struct Count(u32);

#[derive(Newtype, Arbitrary, Clone, Debug, PartialEq, Eq)]
struct Many<Item>(Vec<Item>);

#[derive(Measure, Default, Clone, Debug, PartialEq, Eq)]
struct Tally {
    listed: Vec<Edge>,
    seen: BTreeSet<Edge>,
    spent: Spent,
}

#[derive(Measure, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[measure(saturating)]
struct Spent(u8);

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
struct Spelling;

#[derive(Debug)]
struct Sampled<Value>(Vec<Value>);

impl<Value: Arbitrary> Sampled<Value> {
    fn drawn() -> Result<Sampled<Value>, Reason> {
        let tree = vec(any::<Value>(), 256).new_tree(&mut TestRunner::deterministic())?;
        Ok(Sampled(tree.current()))
    }
}

impl Checked for Said {
    type Error = Refusal;

    fn checked(text: Self::Inner) -> Result<Said, Refusal> {
        if text.is_empty() { Err(Refusal) } else { Ok(Said(text)) }
    }
}

impl Checked for Small {
    type Error = Refusal;

    fn checked(number: Self::Inner) -> Result<Small, Refusal> {
        (number < 1000).then_some(Small(number)).ok_or(Refusal)
    }
}

impl Checked for Digest {
    type Error = Refusal;

    fn checked(text: Self::Inner) -> Result<Digest, Refusal> {
        Some(text).filter(|candidate| candidate.len() == 40).map(Digest).ok_or(Refusal)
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
    fn try_new(above: Edge, below: Edge) -> Result<Ratio, Refusal> {
        Some(Ratio { above, below }).filter(|ratio| ratio.below != Edge::default()).ok_or(Refusal)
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
    assert_eq!(Rounds::new(3).taken(), 3);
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
fn a_derived_measure_joins_field_by_field_and_a_saturating_one_stops_at_its_most() {
    let one = |held: Edge, spent: u8| Tally { listed: vec![held], seen: BTreeSet::from([held]), spent: Spent(spent) };
    let joined =
        Tally { listed: vec![Edge(2), Edge(1)], seen: BTreeSet::from([Edge(1), Edge(2)]), spent: Spent(u8::MAX) };
    assert_eq!(one(Edge(2), 200).joined(one(Edge(1), 100)), joined);
    assert_eq!(Tally::total([one(Edge(2), 200), one(Edge(1), 100)]), joined);
}

#[test]
fn a_derived_arbitrary_generates_the_values_the_wrapped_type_generates() {
    let rounds = Sampled::<Rounds>::drawn().map(|drawn| drawn.0.into_iter().map(Rounds::taken).collect());
    let labels = Sampled::<Label>::drawn().map(|drawn| drawn.0.into_iter().map(Label::taken).collect());
    let wrapped = Sampled::<Wrapper<u16>>::drawn().map(|drawn| drawn.0.into_iter().map(Wrapper::taken).collect());
    let many = Sampled::<Many<u8>>::drawn().map(|drawn| drawn.0.into_iter().map(Many::taken).collect());
    assert_eq!(rounds, Sampled::<usize>::drawn().map(|drawn| drawn.0));
    assert_eq!(labels, Sampled::<String>::drawn().map(|drawn| drawn.0));
    assert_eq!(wrapped, Sampled::<u16>::drawn().map(|drawn| drawn.0));
    assert_eq!(many, Sampled::<Vec<u8>>::drawn().map(|drawn| drawn.0));
}

#[test]
fn a_derived_arbitrary_obeys_the_check_and_the_strategy_the_newtype_names() {
    let checked = |word: &Said| Said::checked(word.clone().taken()).is_ok();
    let hashed = |text: &Digest| text.clone().taken().len() == 40;
    let halved = |number: &Even| number.taken().is_multiple_of(2);
    assert!(Sampled::<Said>::drawn().is_ok_and(|drawn| drawn.0.iter().all(checked)));
    assert!(Sampled::<Small>::drawn().is_ok_and(|drawn| drawn.0.iter().all(|number| number.taken() < 1000)));
    assert!(Sampled::<Digest>::drawn().is_ok_and(|drawn| drawn.0.iter().all(hashed)));
    assert!(Sampled::<Even>::drawn().is_ok_and(|drawn| drawn.0.iter().all(halved)));
}

#[test]
fn a_derived_arbitrary_builds_a_struct_through_the_constructor_it_names() {
    let divided = |ratio: &Ratio| ratio.below != Edge::default();
    assert!(Sampled::<Span>::drawn().is_ok_and(|drawn| drawn.0.iter().all(|span| span.start <= span.end)));
    assert!(Sampled::<Ratio>::drawn().is_ok_and(|drawn| drawn.0.iter().all(divided)));
    assert!(Sampled::<Parity>::drawn().is_ok_and(|drawn| drawn.0.iter().all(|parity| parity.rebuilt() == *parity)));
}

#[test]
fn a_derived_arbitrary_on_an_enum_generates_every_variant_and_refuses_what_cannot_be_built() {
    let shapes = Sampled::<Shape<char>>::drawn();
    let kinds = shapes.map(|drawn| drawn.0.iter().map(Shape::kind).collect::<BTreeSet<Kind>>());
    assert_eq!(kinds, Ok(BTreeSet::from([Kind::Dot, Kind::Line, Kind::Box])));
    assert!(Sampled::<Unbuildable>::drawn().is_err());
}
