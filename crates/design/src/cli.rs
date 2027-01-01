mod failure;
mod request;

use console_ports::{Argument, Environment, Heard, Shown};
use machine::{Answerer, Crew};
use sqlite_ports::Sqlite;

pub use failure::Failure;
use request::{Ground, Request};

#[derive(Debug)]
pub struct Cli {
    request: Request,
    ground: Ground,
    heard: Option<Heard>,
}

impl Cli {
    pub fn parsed(environment: &impl Environment, arguments: &[Argument]) -> Result<Cli, Failure> {
        let request = Request::parsed(arguments)?;
        let ground = request.ground(environment.variables())?;
        let heard = request.heard(environment)?;
        Ok(Cli { request, ground, heard })
    }

    #[must_use]
    pub fn crew(&self) -> Crew<Sqlite> {
        self.ground.crew()
    }

    pub fn told(self, answers: &impl Answerer) -> Result<Shown, Failure> {
        let Cli { request, ground, heard } = self;
        request.told(heard.as_ref(), &ground, answers)
    }
}
