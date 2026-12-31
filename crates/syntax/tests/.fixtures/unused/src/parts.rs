#[derive(Debug)]
pub struct Whole;

#[derive(Debug)]
pub struct Exported;

#[derive(Debug)]
pub enum Looped {
    Once,
}

pub trait Kept {
    const LOST: u8 = 0;

    fn kept(&self) -> Whole;

    fn missed(&self) -> Whole {
        self.kept()
    }
}

impl Kept for Whole {
    fn kept(&self) -> Whole {
        Whole
    }
}

impl Whole {
    pub const SPARED: Whole = Whole;

    #[must_use]
    pub fn given() -> Whole {
        Whole
    }

    #[must_use]
    pub fn made() -> Whole {
        Whole
    }

    #[must_use]
    pub fn tested() -> Whole {
        Whole
    }

    #[must_use]
    pub fn spared(self) -> Whole {
        self
    }
}

impl Looped {
    #[must_use]
    pub fn again(self) -> Looped {
        self.again()
    }
}
