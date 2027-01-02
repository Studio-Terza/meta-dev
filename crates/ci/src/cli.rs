use console_ports::{Answer, Argument};
use machine::{Answerer, Driven};

use crate::failure::Failure;
use crate::kills::Kills;

#[derive(Debug)]
pub struct Cli;

impl Cli {
    pub fn answer(arguments: &[Argument], answers: &impl Answerer) -> Result<Answer, Failure> {
        Kills::try_from(arguments)?.driven(answers).map(Answer::from)
    }
}
