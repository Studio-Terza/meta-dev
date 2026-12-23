use file_ports::Location;

#[derive(strum::IntoStaticStr, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placed {
    #[strum(serialize = "tests")]
    Tests,
    #[strum(serialize = "mutants.out")]
    Mutants,
    #[strum(serialize = "mutants.out/caught.txt")]
    Caught,
    #[strum(serialize = "outcomes.json")]
    Outcomes,
}

impl From<Placed> for Location {
    fn from(placed: Placed) -> Location {
        Location::from(<&str>::from(placed))
    }
}
