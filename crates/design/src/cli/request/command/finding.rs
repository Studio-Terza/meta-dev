use console_ports::Shown;
use file_ports::Text;
use machine::{Ended, Read, Refusal};
use machine_derive::State;
use toml_ports::Toml;

use super::super::{Encoded, Findings, Given, Ground};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;

#[derive(Debug)]
pub struct Found;

#[derive(State, Debug)]
#[state(Next = Ended<Result<Uttered, Failure>>, by = Found::reading)]
pub struct Reading {
    #[asks]
    file: Read,
}

impl Found {
    pub fn begun(ground: &Ground, given: &Given) -> Reading {
        Reading { file: Read(ground.resolved(given).file()) }
    }

    pub fn reading(_state: Reading, read: Result<Text, Refusal>) -> Ended<Result<Uttered, Failure>> {
        let typed = read
            .map_err(Failure::Unfound)
            .and_then(|text| Toml::read::<Findings>(text.read()).map_err(Failure::Unfindable));
        Ended(typed.map(|findings| {
            let shown = Shown::said(format!("{}\n", Encoded::lines([&findings]).read()));
            Uttered::new(shown, Ok(Outcome::Found))
        }))
    }
}
