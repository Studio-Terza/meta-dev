struct Spoken;

impl Spoken {
    fn started(&self) {
        run!(std::process::Command::new("ls"));
    }
}
