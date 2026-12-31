use std::collections::BTreeSet;
use std::process::ExitCode;

use console_ports::{Answer, Argument, Code, Process};
use file_ports::{Disk, FileFailure, Files, Location, Naming};
use graph::{Documented, Graph, Undocumented};

#[derive(Debug, thiserror::Error)]
enum Failure {
    #[error("usage: graph <directory of rustdoc JSON> [type]")]
    Unasked,
    #[error(transparent)]
    Unread(#[from] FileFailure),
    #[error(transparent)]
    Undocumented(#[from] Undocumented),
}

impl Failure {
    fn answered(arguments: &[Argument]) -> Result<Answer, Failure> {
        let directory = Location::from(arguments.first().ok_or(Failure::Unasked)?);
        let printed: BTreeSet<Location> = Disk.entries(&directory)?.into_iter().collect();
        let docs = printed
            .into_iter()
            .filter(|path| path.name(Naming::Extension) == Some(Location::from("json")))
            .map(|path| Documented::read(&path))
            .collect::<Result<Vec<Documented>, Undocumented>>()?;
        let graph = Graph::of(&docs);
        let getters = graph.getters().iter().map(ToString::to_string).collect::<Vec<String>>();
        let bared = graph.bared().iter().map(ToString::to_string).collect::<Vec<String>>();
        let circled = graph.circled().iter().map(ToString::to_string).collect::<Vec<String>>();
        let strays = docs.iter().flat_map(Documented::strays).map(|stray| stray.to_string()).collect::<Vec<String>>();
        let refused = [getters, bared, circled, strays].concat().concat();
        let judged = if refused.is_empty() { Answer::new(Code::Passed) } else { Answer::complained(refused) };
        Ok(judged.showing(graph.shown(arguments.get(1))))
    }
}

fn main() -> ExitCode {
    Process::tell(|arguments| Answer::answered(Failure::answered(&arguments)))
}
