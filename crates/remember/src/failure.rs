use digest_ports::Digested;
use json_ports::JsonFailure;
use machine::Refusal;
use toml_ports::TomlFailure;
use transcript_ports::Blank;

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error("the ruling tree in .meta/rulings.json does not read as its typed JSON, so it is left as it is: {0}")]
    Unrooted(#[source] JsonFailure),
    #[error("cannot write a prompt or the ruling tree as JSON: {0}")]
    Unencoded(#[from] JsonFailure),
    #[error("the backtest names a session or a time that does not read: {0}")]
    Unplaced(#[from] Blank),
    #[error("cannot render the recall record as TOML: {0}")]
    Unwritten(#[source] TomlFailure),
    #[error("the recall record does not read as its typed TOML: {0}")]
    Unrecorded(#[source] TomlFailure),
    #[error(
        "the recall record measured search {recorded}, but the search now digests to {current}; run design recall on the held-out slice and commit its record"
    )]
    Stale { recorded: Digested, current: Digested },
}
