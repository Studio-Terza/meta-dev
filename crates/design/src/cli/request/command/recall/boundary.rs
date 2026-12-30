use digest_ports::Digested;

#[derive(Debug)]
pub struct Search;

impl Search {
    const SOURCES: [&'static str; 8] = [
        include_str!("../../../../../../design-messages/src/owner_said/boundary.rs"),
        include_str!("../hook/answers.rs"),
        include_str!("../hook/answers/boundary.rs"),
        include_str!("../hook/tree.rs"),
        include_str!("../hook/tree/boundary.rs"),
        include_str!("../../../../../../claude-ports/src/lib.rs"),
        include_str!("slice.rs"),
        include_str!("../../../../../../transcript-ports/src/record/boundary/entry/voice.rs"),
    ];

    pub fn digest() -> Digested {
        Digested::of(Search::SOURCES.concat().as_bytes())
    }
}
