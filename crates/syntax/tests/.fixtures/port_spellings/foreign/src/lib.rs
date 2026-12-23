use clap::{self as process, Command};

struct Foreign;

impl Foreign {
    fn started(&self) {
        Command::new("ls");
        process::Command::new("ls");
    }
}
