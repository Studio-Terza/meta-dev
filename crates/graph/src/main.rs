use std::ffi::OsStr;
use std::process::ExitCode;

use console_ports::{Answer, Argument, Process};
use file_ports::{Disk, FileFailure, Files, Location, Naming};
use graph::Graph;
use json_ports::{Json, JsonFailure};
use rustdoc_types::Crate;

#[derive(Debug, thiserror::Error)]
enum Failure {
    #[error("usage: graph <directory of rustdoc JSON> [type]")]
    Unasked,
    #[error(transparent)]
    Unread(#[from] FileFailure),
    #[error(transparent)]
    Unparsed(#[from] JsonFailure),
}

impl Failure {
    fn answered(arguments: &[Argument]) -> Result<Answer, Failure> {
        let directory = Location::new(arguments.first().ok_or(Failure::Unasked)?.as_os_str());
        let printed = Disk.entries(&directory)?.into_iter();
        let docs = printed
            .filter(|path| path.name(Naming::Extension) == Some(OsStr::new("json")))
            .map(|path| Ok(Json::read::<Crate>(Disk.read_text(&path)?.read())?))
            .collect::<Result<Vec<Crate>, Failure>>()?;
        let who = arguments.get(1).and_then(|argument| argument.as_os_str().to_str());
        let graph = Graph::of(&docs);
        let getters: String = graph.getters().into_iter().collect();
        let judged = if getters.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE };
        Ok(Answer::complained(judged, getters).showing(graph.shown(who)))
    }
}

fn main() -> ExitCode {
    Process::tell(|arguments| Answer::answered(Failure::answered(&arguments)))
}
