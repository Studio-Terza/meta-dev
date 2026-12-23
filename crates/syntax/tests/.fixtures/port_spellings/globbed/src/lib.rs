use std::process::*;

struct Globbed;

impl Globbed {
    fn started(&self) {
        Command::new("ls");
    }
}
