use std::process::Command;

struct Spawns;

impl Spawns {
    fn started(&self) {
        Command::new(env!("CARGO_BIN_EXE_tested"));
    }
}
