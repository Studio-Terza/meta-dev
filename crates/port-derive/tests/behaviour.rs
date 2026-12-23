use file_ports::Text;
use number_ports::Count;
use port_core::{Ask, Protocol, Real, Serve};
use port_derive::{Ask, Protocol, Real};

#[derive(Ask, Debug)]
#[ask(Answer = Vec<Text>)]
struct Sessions;

#[derive(Ask, Debug)]
#[ask(Answer = Count)]
struct Counted(Sessions);

#[derive(Ask, Debug)]
#[ask(Answer = Asked::Answer)]
struct Relayed<Asked: Ask>(Asked);

#[derive(Protocol, Clone, Debug, PartialEq, Eq)]
#[protocol(name = "session-list")]
struct Listing(Vec<Text>);

#[derive(Real, Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Sessioned;

#[derive(Debug)]
struct Memory {
    listing: Listing,
}

#[derive(Debug, PartialEq, Eq)]
struct Rendered<Written>(Written);

#[derive(Debug, PartialEq, Eq)]
struct Adapted<Adapter>(Adapter);

impl Serve<Sessions> for Memory {
    fn ask(&self, _: Sessions) -> Vec<Text> {
        self.listing.0.clone()
    }
}

impl Serve<Counted> for Memory {
    fn ask(&self, Counted(sessions): Counted) -> Count {
        Count::of(self.ask(sessions))
    }
}

impl<Asked: Ask> Serve<Relayed<Asked>> for Memory
where
    Memory: Serve<Asked>,
{
    fn ask(&self, Relayed(asked): Relayed<Asked>) -> Asked::Answer {
        self.ask(asked)
    }
}

impl<Written: Protocol> From<Written> for Rendered<Written> {
    fn from(written: Written) -> Rendered<Written> {
        Rendered(written)
    }
}

impl<Adapter: Real> From<Adapter> for Adapted<Adapter> {
    fn from(adapter: Adapter) -> Adapted<Adapter> {
        Adapted(adapter)
    }
}

#[test]
fn a_derived_ask_is_answered_with_the_type_it_names() {
    let held = Memory { listing: Listing(vec![Text::from("a")]) };
    assert_eq!(held.ask(Sessions), vec![Text::from("a")]);
    assert_eq!(held.ask(Counted(Sessions)), Count::new(1));
    assert_eq!(held.ask(Relayed(Counted(Sessions))), Count::new(1));
}

#[test]
fn a_derived_protocol_renders_a_text_format_and_a_derived_real_marks_a_real_adapter() {
    let listing = Listing(vec![Text::from("a")]);
    assert_eq!(Rendered::from(listing.clone()), Rendered(listing));
    assert_eq!(Adapted::from(Sessioned), Adapted(Sessioned));
}
