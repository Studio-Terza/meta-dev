use clap::{self as proc};
fn f() {
    proc::Command::new("ls").status();
}
