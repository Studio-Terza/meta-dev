pub mod starts;
pub struct Spawned { pub program: String }
impl Spawned { pub fn run(&self) { let text_format = &self.program; std::process::Command::new(text_format); std::fs::read(text_format); } }
