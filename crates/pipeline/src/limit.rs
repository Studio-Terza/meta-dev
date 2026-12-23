#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Within,
    Warned,
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit<Measured: PartialOrd> {
    warn: Measured,
    block: Option<Measured>,
}

impl<Measured: PartialOrd> Limit<Measured> {
    pub fn warned(warn: Measured, block: Option<Measured>) -> Limit<Measured> {
        Limit { warn, block }
    }

    pub fn judged(&self, measured: &Measured) -> Verdict {
        if self.block.as_ref().is_some_and(|block| measured > block) {
            Verdict::Over
        } else if *measured > self.warn {
            Verdict::Warned
        } else {
            Verdict::Within
        }
    }
}
