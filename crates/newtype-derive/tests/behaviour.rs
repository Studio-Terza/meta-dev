use std::process::ExitCode;
use std::str::FromStr;

use json_ports::{Format, Json};
use newtype::Newtype;
use newtype_derive::{Arbitrary, Deserialize, Display, Newtype, Parsed, Serialize};
use test_failure::{Drawn, Failed, Passed};

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the value is refused")]
struct Refusal;

#[derive(Newtype, Arbitrary, Display, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Wrapper(u16);

#[derive(Parsed, Serialize, Clone, Debug, PartialEq, Eq)]
struct Digest(String);

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Above,
    Below,
}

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
        Passed::always(&Drawn::<Wrapper>::any(), |drawn| {
            let written = Json::Compact.written(&drawn)?.to_string();
            Passed::all([
                Passed::equal(&Json::read(&written)?, &Wrapper::new(drawn.0)),
                Passed::equal(&drawn.to_string(), &written),
            ])
        }),
        Passed::equal(&Json::read(&Json::Compact.written(&digest)?.to_string())?, &digest),
        Passed::always(&Drawn::<Side>::any(), |side| Passed::equal(&[Side::Above, Side::Below].contains(&side), &true)),
        Passed::equal(&Json::read::<Digest>(r#""short""#).is_err(), &true),
    ])
}
