use strum::VariantArray;
use variant_ports::Enumerated;

#[derive(VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Gate {
    Structural,
    Signal,
}

#[test]
fn every_listed_variant_is_enumerated_in_the_order_it_is_written() {
    assert_eq!(<Gate as Enumerated>::VARIANTS, [Gate::Structural, Gate::Signal]);
}
