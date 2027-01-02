use design_ports::Agent;
use file_ports::Location;
use git_ports::Repository;
use machine::{Answerer, Read, Refusal, Request};
use toml_ports::Toml;

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
pub struct Origin {
    checkout: Location,
    repository: Repository,
}

#[derive(Debug)]
pub struct Origins {
    file: Location,
}

impl Origins {
    pub fn new(file: Location) -> Origins {
        Origins { file }
    }
}

impl Request for Origins {
    type Answer = Origin;

    fn answer(&self, answers: &impl Answerer) -> Result<Origin, Refusal> {
        let read = Read::new(self.file.clone()).answer(answers)?.decoded::<Toml, Origin>();
        read.map_err(|unread| Refusal::said(format_args!("{}: {unread}", self.file.display())))
    }
}

impl Origin {
    pub fn agents(
        &self,
        home: &Location,
        workspace: &Location,
        harness: &Location,
        path: &Location,
        folder: &Location,
    ) -> [Agent; 3] {
        [
            Agent::installing(&self.repository, path.clone(), folder.clone()),
            Agent::clearing(workspace, &home.join(self.checkout.clone()), path.clone(), folder.clone()),
            Agent::ending(harness, path.clone(), folder.clone()),
        ]
    }
}
