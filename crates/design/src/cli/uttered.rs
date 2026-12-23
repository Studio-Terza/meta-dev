use console_ports::Shown;
use machine::Asked;

use super::failure::Failure;
use crate::Outcome;

#[derive(Debug)]
pub struct Uttered {
    shown: Shown,
    ended: Result<Outcome, Failure>,
    asked: Vec<Asked>,
}

impl Uttered {
    pub(crate) fn new(shown: Shown, ended: Result<Outcome, Failure>) -> Uttered {
        Uttered { shown, ended, asked: Vec::new() }
    }

    pub(crate) fn silent(ended: Result<Outcome, Failure>) -> Uttered {
        Uttered::new(Shown::default(), ended)
    }

    pub(crate) fn asking(self, asked: Vec<Asked>) -> Uttered {
        Uttered { asked, ..self }
    }

    pub fn made<Held>(self, built: impl FnOnce(Shown, Result<Outcome, Failure>) -> Held) -> Held {
        built(self.shown, self.ended)
    }
}

impl AsRef<[Asked]> for Uttered {
    fn as_ref(&self) -> &[Asked] {
        &self.asked
    }
}
