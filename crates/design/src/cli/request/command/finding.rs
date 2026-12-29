use console_ports::Shown;
use machine::{Edge, Ended, Read, Request, State};
use machine_derive::Asking;
use toml_ports::Toml;

use super::super::{Encoded, Findings, Given, Ground};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;

#[derive(Debug)]
pub struct Found(Given);

impl Found {
    #[must_use]
    pub fn new(file: Given) -> Found {
        Found(file)
    }
}

#[derive(Asking, Debug)]
pub struct Reading {
    #[asks]
    file: Read,
}

impl Edge<&Ground> for Found {
    type Next = Reading;

    fn take(self, ground: &Ground) -> Reading {
        Reading { file: Read::new(ground.resolved(&self.0).file()) }
    }
}

impl State for Reading {
    type Next = Ended<Result<Uttered, Failure>>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Ended<Result<Uttered, Failure>> {
        let typed = read
            .map_err(Failure::Unfound)
            .and_then(|text| Toml::read::<Findings>(text.read()).map_err(Failure::Unfindable));
        Ended::new(typed.map(|findings| {
            let shown = Shown::said(format!("{}\n", Encoded::lines([&findings]).read()));
            Uttered::new(shown, Ok(Outcome::Found))
        }))
    }
}
