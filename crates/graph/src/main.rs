use std::ffi::OsStr;
use std::process::ExitCode;

use console_ports::{Answer, Argument, Process};
use file_ports::{Disk, FileFailure, Files, Naming};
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
        let directory = arguments.first().ok_or(Failure::Unasked)?.path();
        let printed = Disk.entries(&directory)?.into_iter();
        let docs = printed
            .filter(|path| path.name(Naming::Extension) == Some(OsStr::new("json")))
            .map(|path| Ok(Json::read::<Crate>(Disk.read_text(&path)?.read())?))
            .collect::<Result<Vec<Crate>, Failure>>()?;
        let who = arguments.get(1).and_then(Argument::text);
        Ok(Answer::new(ExitCode::SUCCESS).showing(Graph::of(&docs).shown(who)))
    }
}

fn main() -> ExitCode {
    Process::tell(|arguments| Answer::answered(Failure::answered(&arguments)))
}
