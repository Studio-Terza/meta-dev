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
struct Wrapper<Wrapped>(Wrapped);

#[derive(Parsed, Arbitrary, Serialize, Clone, Debug, PartialEq, Eq)]
#[newtype(checked, strategy = "[0-9a-f]{40}")]
struct Digest(String);

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
#[newtype(checked, from = Ratio::try_new)]
struct Ratio {
    above: Edge,
    below: Edge,
}

#[derive(Newtype, Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
struct Edge(u8);

impl FromStr for Digest {
    type Err = Refusal;

    fn from_str(text: &str) -> Result<Digest, Refusal> {
        Some(text).filter(|candidate| candidate.len() == 40).map(|kept| Digest(kept.to_owned())).ok_or(Refusal)
    }
}

impl Ratio {
    fn try_new(above: Edge, below: Edge) -> Result<Ratio, Refusal> {
        Some(Ratio { above, below }).filter(|ratio| ratio.below != Edge(0)).ok_or(Refusal)
    }
}

#[test]
fn a_generated_value_reads_back_as_itself_and_a_checked_one_is_only_what_its_check_admits() -> Result<ExitCode, Failed>
{
    Passed::all([
        Passed::always(&Drawn::<Wrapper<u16>>::any(), |drawn| {
            let written = Json::Compact.written(&drawn)?.to_string();
            Passed::all([
                Passed::equal(&Json::read(&written)?, &Wrapper::new(drawn.0)),
                Passed::equal(&drawn.to_string(), &written),
            ])
        }),
        Passed::always(&Drawn::<Digest>::any(), |drawn| {
            Passed::equal(&Json::read(&Json::Compact.written(&drawn)?.to_string())?, &drawn)
        }),
        Passed::always(&Drawn::<Ratio>::any(), |ratio| {
            Passed::equal(&Ratio::try_new(ratio.above, ratio.below), &Ok(ratio))
        }),
        Passed::equal(&Json::read::<Digest>(r#""short""#).is_err(), &true),
    ])
}
