use std::option::Option as Perhaps;

#[derive(Clone)]
pub struct Raw;
pub struct Parsed;
pub struct Refusal;

pub enum Age {
    Fresh,
    Stale,
}

impl Raw {
    pub fn fresh(self) -> Option<Raw> { Some(self) }
    pub fn vetted(&self) -> Result<&Raw, Refusal> { Ok(self) }
    pub fn renamed(&self) -> Perhaps<&Self> { Some(self) }
    fn hidden(self) -> Result<Self, Refusal> { Ok(self) }
    pub fn parsed(self) -> Result<Parsed, Refusal> { Ok(Parsed) }
    pub fn aged(&self) -> Age { Age::Fresh }
    pub fn copied(&self) -> Option<Raw> { Some(Raw) }
    pub fn changed(self) -> Raw { self }
}

impl Parsed {
    pub fn checked(raw: Raw) -> Result<Raw, Refusal> { Ok(raw) }
    pub fn borrowed(raw: &Raw) -> Option<&Raw> { Some(raw) }
    pub fn read(raw: &Raw) -> Result<Parsed, Refusal> { Ok(Parsed) }
    pub fn found(raws: &[Raw]) -> Option<&Raw> { raws.first() }
}

pub struct Countdown;

impl Iterator for Countdown {
    type Item = Raw;
    fn next(&mut self) -> Option<Raw> { None }
}
