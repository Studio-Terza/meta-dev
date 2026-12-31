use invariants::{Ignoring, ignored};

ignored! {
    enum Ignored {
        Wide => "a count too wide for a byte is not a byte count",
    }
}

#[test]
fn an_ignored_failure_leaves_nothing_and_its_reason_is_said() {
    let fitted = [300_u16, 30_u16].map(|count| u8::try_from(count).ignoring(Ignored::Wide));
    assert_eq!(fitted, [None, Some(30)]);
    assert_eq!(Ignored::Wide.to_string(), "a count too wide for a byte is not a byte count");
}
