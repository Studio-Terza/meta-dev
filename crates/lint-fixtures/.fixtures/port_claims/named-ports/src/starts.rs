use std::process::{self as run, Command as Run, ExitCode};

pub struct Started;

impl Started {
    pub fn renamed(self) -> Started {
        Run::new("ls").status();
        self
    }

    pub fn through_the_module(self) -> Started {
        run::Command::new("ls").spawn();
        self
    }

    pub fn in_a_macro(self) -> Started {
        assert!(std::process::Command::new("ls").status().is_ok());
        self
    }

    pub fn ended(self) -> ExitCode {
        ExitCode::SUCCESS
    }
}

pub struct Command;

impl Command {
    pub fn started(self) -> Command {
        Command
    }
}
