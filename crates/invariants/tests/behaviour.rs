use invariants::{Ignore, Ignoring};

#[derive(strum::Display, Clone, Copy, Debug)]
enum Ignored {
    #[strum(serialize = "a count too wide for a byte is not a byte count")]
    Wide,
}

impl Ignore for Ignored {}

#[test]
fn an_ignored_failure_leaves_nothing() {
    let fitted = [300_u16, 30_u16].map(|count| u8::try_from(count).ignoring(Ignored::Wide));
    assert_eq!(fitted, [None, Some(30)]);
}
