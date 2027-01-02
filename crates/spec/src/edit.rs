use console_ports::Shown;
use file_ports::{Location, Text};
use json_derive::{Foreign, Ours};
use json_ports::Decode;
use machine::{Answerer, Driven, Ended, Read, Refusal, State, Step};
use machine_derive::Asking;
use toml_ports::Toml;

use crate::spec::Spec;
use crate::typed::{Configured, Typed};

#[derive(Foreign, Debug, serde::Deserialize)]
pub struct Edit {
    tool_input: Edited,
}

#[derive(Debug, serde::Deserialize)]
struct Edited {
    file_path: Location,
}

#[derive(Ours, serde::Serialize, Debug)]
pub struct Misread {
    path: Location,
    typed: Typed,
    read: Shown,
}

#[derive(Asking, Debug)]
struct Configuring {
    #[asks]
    configured: Read,
    local: Location,
    file: Location,
    home: Location,
}

#[derive(Asking, Debug)]
struct Rereading {
    #[asks]
    edited: Read,
    path: Location,
}

impl Edit {
    pub fn answered(
        self,
        home: Location,
        local: Location,
        answers: &impl Answerer,
    ) -> Result<Option<Misread>, Refusal> {
        let file = home.join(self.tool_input.file_path);
        Configuring { configured: Read::new(local.clone()), local, file, home }.driven(answers)
    }
}

impl Misread {
    fn of<Held: Decode>(path: Location, typed: Typed, text: &Text) -> Option<Misread> {
        Toml::misread::<Held>(text).map(|why| Misread { path, typed, read: Shown::said(why) })
    }
}

impl State for Configuring {
    type Failure = Refusal;
    type Next = Step<Rereading, Option<Misread>>;

    fn next(self, text: Text) -> Result<Self::Next, Refusal> {
        let Configuring { local, file, home, .. } = self;
        let path = home.relative(&file);
        if file == local {
            Ok(Step::Ended(Misread::of::<Configured>(path, Typed::Local, &text)))
        } else {
            let configured = Configured::read(&local, &text)?;
            let edited = configured.spec(&home, &file).map(|spec| Read::new(spec.clone()));
            Ok(edited.map_or(Step::Ended(None), |edited| Step::Next(Rereading { edited, path })))
        }
    }
}

impl State for Rereading {
    type Failure = Refusal;
    type Next = Ended<Option<Misread>>;

    fn next(self, text: Text) -> Result<Ended<Option<Misread>>, Refusal> {
        Ok(Ended(Misread::of::<Spec>(self.path, Typed::Spec, &text)))
    }
}
