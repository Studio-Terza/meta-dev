#[derive(Debug)]
pub struct Helped;

impl Helped {
    #[must_use]
    pub fn asked() -> Helped {
        Helped
    }

    #[must_use]
    pub fn unasked() -> Helped {
        Helped
    }
}
