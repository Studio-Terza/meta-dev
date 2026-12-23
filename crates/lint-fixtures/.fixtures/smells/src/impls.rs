use crate::kinds::{Plainer, Shaped};

impl Shaped for &Plainer {
    const SIDES: u8 = 4;

    type Unit = u8;

    fn sides(&self) -> u8 {
        Self::SIDES
    }
}
