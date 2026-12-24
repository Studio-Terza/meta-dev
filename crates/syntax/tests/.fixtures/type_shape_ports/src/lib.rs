pub struct Spelled { pub text: String }
impl Spelled { pub fn read(text: &str) -> Spelled { Spelled { text: std::fs::read_to_string(text).unwrap_or_default() } } }
impl Spelled { pub fn started() -> std::process::Command { std::process::Command::new("true") } }
