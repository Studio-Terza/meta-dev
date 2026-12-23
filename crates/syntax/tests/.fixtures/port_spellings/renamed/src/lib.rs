use std::process::{self as spawning};

struct Renamed;

impl Renamed {
    fn started(&self) {
        spawning::Command::new("ls");
    }
}
