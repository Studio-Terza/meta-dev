use file_ports::Text;
use newtype::Checked;
use newtype_derive::{CheckedDeserialize, Display, Newtype};

use crate::blank::Blank;

#[derive(Newtype, Display, CheckedDeserialize, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
pub struct AgentId(Text);

impl Checked for AgentId {
    type Error = Blank;

    fn checked(text: Text) -> Result<AgentId, Blank> {
        Blank::unless(text, AgentId)
    }
}
