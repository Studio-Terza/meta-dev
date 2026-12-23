use newtype::Wrapping;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};

use crate::Count;

#[derive(
    Newtype, Display, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct Amount(isize);

impl Amount {
    #[must_use]
    pub fn net(gained: Count, lost: Count) -> Amount {
        let [up, down] = [gained, lost].map(Count::taken);
        Amount(0_isize.saturating_add_unsigned(up).saturating_sub_unsigned(down))
    }
}
