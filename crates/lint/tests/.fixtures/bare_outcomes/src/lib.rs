pub struct Switch;
pub struct Refusal;
pub struct Reading;

impl Switch {
    pub fn is_on(&self) -> bool { true }
    fn is_off(&self) -> bool { false }
    pub fn saved(&self) -> Result<(), Refusal> { Ok(()) }
    pub fn written(&self) -> std::io::Result<()> { Ok(()) }
    pub fn nested(&self) -> Result<Result<(), Refusal>, Refusal> { Ok(Ok(())) }
    pub fn flagged(&self) -> Result<bool, Refusal> { Ok(true) }
    pub fn refusal(&self) -> Option<Refusal> { None }
    pub fn reading(&self) -> Option<Reading> { None }
    pub fn read(&self) -> Result<Reading, Refusal> { Ok(Reading) }
}

impl PartialEq for Switch {
    fn eq(&self, _: &Switch) -> bool { true }
}

pub trait Check {
    fn passes(&self) -> bool;
}

#[cfg(test)]
fn tested() -> bool { true }
