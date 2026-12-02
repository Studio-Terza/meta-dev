mod boundary;

use std::collections::BTreeSet;
use std::path::PathBuf;

use console_ports::Shown;
use design_messages::{OwnerHistory, Said};
use file_ports::{Bytes, Files};
use grammar::lines::Lines;
use invariants::Ignoring;
use json_ports::Json;
use store_ports::Store;
use timer_ports::Timeout;

use super::Ground;
use super::crew::{Asked, Model, Prompt, Tape};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use boundary::Window;
pub use boundary::{Attached, Ideals};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Consolidate {
    ideals: PathBuf,
}

impl Consolidate {
    const TIMEOUT: Timeout = Timeout::new(1800);

    pub fn new(ideals: PathBuf) -> Consolidate {
        Consolidate { ideals }
    }

    pub fn read(text: &str) -> Vec<Attached> {
        Lines::from(text).into_iter().filter_map(|line| Json::read(&line).ignoring(Ignored::Unlabelled)).collect()
    }

    pub fn answered<F: Files, S: Store>(&self, ground: &Ground<'_, F, S>, tape: &Tape<'_>) -> Result<Uttered, Failure> {
        let history: Vec<Said> = ground.store().read(OwnerHistory)?;
        let windows = history.len().div_ceil(Window::SIZE);
        let attached = (0..windows).try_fold(Vec::new(), |attached, index| {
            let window = Window::new(&history, index, &attached);
            let reply = tape.replied(Model::Sonnet, &Prompt::from(&window), Consolidate::TIMEOUT)?;
            Ok::<Vec<Attached>, Asked>(window.attached(attached, reply.as_ref()))
        })?;
        let lines = attached.iter().map(Json::written).collect::<Result<Vec<String>, _>>().map_err(Failure::Render)?;
        let written = [lines.join("\n"), String::new()].join("\n");
        ground.files().write(&ground.resolved(&self.ideals), Bytes::from(written.as_str()))?;
        let names: BTreeSet<&str> = attached.iter().map(Attached::ideal).collect();
        let quoted: BTreeSet<_> = attached.iter().map(Attached::uuid).collect();
        let summary = format!(
            "messages\t{}\nwindows\t{windows}\nideals\t{}\nattached\t{}\nquoted\t{}\n",
            history.len(),
            names.len(),
            attached.len(),
            quoted.len()
        );
        Ok(Uttered::new(Shown::said(summary), Ok(Outcome::Labelled)))
    }
}
