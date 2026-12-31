use console_ports::{Answer, Argument};
use machine::{Answerer, Driven};

use crate::kills::Kills;

#[derive(Debug)]
pub struct Cli;

impl Cli {
    #[must_use]
    pub fn answer(arguments: &[Argument], answers: &impl Answerer) -> Answer {
        Answer::reported(Kills::try_from(arguments).and_then(|kills| kills.driven(answers)))
    }
}
