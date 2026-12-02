pub struct Spawned { pub program: String }
impl Spawned { pub fn run(&self) { std::process::Command::new(&self.program); std::fs::read(&self.program); } }
