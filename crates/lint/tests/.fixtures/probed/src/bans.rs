struct Kept;

struct Name;

struct Failure;

impl std::error::Error for Failure {}

impl Kept {
    fn flagged(&self) -> bool {
        false
    }

    fn effected(&self) -> Result<(), Failure> {
        Ok(())
    }

    fn refused(&self) -> Option<Failure> {
        None
    }

    fn present(&self) -> Option<()> {
        None
    }

    fn erased(&self, shown: &dyn std::fmt::Display) -> Name {
        Name::from("")
    }

    fn unlimited(self) -> Name {
        Name::sized(u32::MAX)
    }

    fn validated(self) -> Result<Kept, Failure> {
        Ok(self)
    }
}

impl TryFrom<&str> for Kept {
    type Error = Failure;

    fn try_from(text: &str) -> Result<Kept, Failure> {
        match text {
            "" => Err(Failure),
            _ => Ok(Kept),
        }
    }
}
