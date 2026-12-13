use strum::{EnumMessage, VariantArray};
use variant_ports::{Enumerated, Meaning};

#[derive(EnumMessage, VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Gate {
    #[strum(message = "a gate that blocks a merge")]
    Structural,
    #[strum(message = "a gate that is recorded and reported")]
    Signal,
    Unmeant,
}

#[test]
fn every_listed_variant_is_enumerated_in_the_order_it_is_written() {
    assert_eq!(<Gate as Enumerated>::VARIANTS, [Gate::Structural, Gate::Signal, Gate::Unmeant]);
}

#[test]
fn a_variant_means_the_message_it_carries_and_an_unmeant_variant_means_nothing() {
    let said = |gate: Gate| gate.meaning().to_string();
    assert_eq!(said(Gate::Structural), "a gate that blocks a merge");
    assert_eq!(said(Gate::Signal), "a gate that is recorded and reported");
    assert_eq!(said(Gate::Unmeant), "");
}
