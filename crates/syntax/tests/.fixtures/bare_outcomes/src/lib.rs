pub mod in_macro;
pub mod optional;
pub mod out;
pub mod renamed;
pub mod trait_impl;

pub struct Switch;
pub struct Refusal;
pub struct Reading;
pub struct Broke;

impl std::error::Error for Broke {}

impl Switch {
    pub fn is_on(&self) -> bool { true }
    fn is_off(&self) -> bool { false }
    pub fn saved(&self) -> Result<(), Refusal> { Ok(()) }
    pub fn written(&self) -> std::io::Result<()> { Ok(()) }
    pub fn nested(&self) -> Result<Result<(), Refusal>, Refusal> { Ok(Ok(())) }
    pub fn flagged(&self) -> Result<bool, Refusal> { Ok(true) }
    pub fn refusal(&self) -> Option<Refusal> { None }
    pub fn broke(&self) -> Option<Broke> { None }
    pub fn refusals(&self) -> Vec<Refusal> { Vec::new() }
    pub fn reading(&self) -> Option<Reading> { None }
    pub fn read(&self) -> Result<Reading, Refusal> { Ok(Reading) }
    pub fn present(&self) -> Option<()> { Some(()) }
    pub fn found(&self, here: u8) -> Option<u8> { (here > 0).then_some(()).map(|()| here) }
    pub fn witnessed(&self, here: u8) -> Option<u8> { Some(here).filter(|found| *found > 0) }
    pub fn flags(&self) -> Vec<bool> { Vec::new() }
    pub fn pair(&self) -> Option<(u8, u8)> { Some((1, 2)) }
}

impl Reading {
    pub fn local(&self) -> u8 {
        impl Clone for Marked { fn clone(&self) -> Marked { Marked { seen: None } } }
        0
    }
    pub fn after(&self) -> bool { true }
}

pub struct Marked {
    pub seen: Option<()>,
}

impl PartialEq for Switch {
    fn eq(&self, _: &Switch) -> bool { true }
}

pub trait Check {
    fn passes(&self) -> bool;
}

#[cfg(test)]
fn tested() -> bool { true }
