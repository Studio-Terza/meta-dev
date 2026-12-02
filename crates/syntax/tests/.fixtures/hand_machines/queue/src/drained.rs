use machine::*;

pub struct Settled;

impl<C> Place<C, u8> for Settled {
    fn placed(self, _: &mut C, key: u8) -> u8 {
        key
    }
}
