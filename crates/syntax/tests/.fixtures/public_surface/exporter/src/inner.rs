pub struct Used {
    pub field: Field,
    kept: Hidden,
}
pub struct Unused;
pub struct Field(pub Variant);
pub enum Variant {
    Only(Hidden),
}
pub struct Hidden;
pub struct Refusal;

impl TryFrom<u8> for Used {
    type Error = Refusal;

    fn try_from(_: u8) -> Result<Used, Refusal> {
        let unseen: Option<Unused> = None;
        unseen.map_or(Err(Refusal), |_| Err(Refusal))
    }
}

impl Used {
    fn private(&self) -> Unused {
        Unused
    }
}

pub trait Shown {
    fn shown(&self);
}

pub struct Late {
    pub probe: Probe,
}
pub struct Probe;
pub struct Lonely;

const NONE: Option<Lonely> = None;
