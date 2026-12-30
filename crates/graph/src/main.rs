use std::process::ExitCode;

use console_ports::{Answer, Argument, Code, Process};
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
        let directory = Location::from(arguments.first().ok_or(Failure::Unasked)?);
        let printed = Disk.entries(&directory)?.into_iter();
        let docs = printed
            .filter(|path| path.name(Naming::Extension) == Some("json"))
            .map(|path| Ok(Disk.read_text(&path)?.decoded::<Json, Crate>()?))
            .collect::<Result<Vec<Crate>, Failure>>()?;
        let who = arguments.get(1).map(Argument::to_string);
        let graph = Graph::of(&docs);
        let getters: String = graph.getters().iter().map(ToString::to_string).collect();
        let judged = if getters.is_empty() { Answer::new(Code::Passed) } else { Answer::complained(getters) };
        Ok(judged.showing(graph.shown(who.as_deref())))
    }
}

fn main() -> ExitCode {
    Process::tell(|arguments| Answer::answered(Failure::answered(&arguments)))
}
