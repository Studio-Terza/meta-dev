use std::process::Command;
fn f() {
    Command::new("ls").status();
}
const PATH: &str = "/bin/tool";
struct Spawns;
impl Spawns {
    fn own() { Command::new(env!("CARGO_BIN_EXE_tool")).status(); }
    fn package() { Command::new(env!("CARGO_BIN_EXE_corpus")).status(); }
    fn foreign() { Command::new(env!("CARGO_BIN_EXE_design")).status(); }
    fn program() { Command::new("git").status(); }
    fn constant() { Command::new(PATH).status(); }
    fn variable() { Command::new(env!("PATH")).status(); }
}
