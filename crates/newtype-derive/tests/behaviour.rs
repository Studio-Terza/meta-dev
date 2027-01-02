use std::process::ExitCode;
use std::str::FromStr;

use json_ports::{Format, Json};
use newtype::Newtype;
use newtype_derive::{Deserialize, Display, Newtype, Parsed, Serialize};
use test_failure::{Drawn, Failed, Passed};

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the value is refused")]
struct Refusal;

#[derive(Newtype, Display, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Wrapper(u16);

#[derive(Parsed, Serialize, Clone, Debug, PartialEq, Eq)]
struct Digest(String);

impl FromStr for Digest {
    type Err = Refusal;

    fn from_str(text: &str) -> Result<Digest, Refusal> {
        Some(text).filter(|candidate| candidate.len() == 40).map(|kept| Digest(kept.to_owned())).ok_or(Refusal)
    }
}

#[test]
fn a_generated_value_reads_back_as_itself_and_a_parsed_one_is_only_what_its_check_admits() -> Result<ExitCode, Failed> {
    let digest = Digest("0f".repeat(20));
    Passed::all([
        Passed::always(&Drawn::<u16>::any(), |drawn| {
            let wrapped = Wrapper::new(drawn);
            let written = Json::Compact.written(&wrapped)?.to_string();
            Passed::all([
                Passed::equal(&Json::read(&written)?, &wrapped),
                Passed::equal(&wrapped.to_string(), &drawn.to_string()),
            ])
        }),
        Passed::equal(&Json::read(&Json::Compact.written(&digest)?.to_string())?, &digest),
        Passed::equal(&"short".parse::<Digest>(), &Err(Refusal)),
        Passed::equal(
            &Json::read::<Digest>(r#""short""#).map_err(|unread| unread.to_string()),
            &Err(Refusal.to_string()),
        ),
    ])
}
