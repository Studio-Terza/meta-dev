use std::process::{Command, ExitCode};

use test_failure::Failed;

const ASKED: [&[&str]; 18] = [
    &[],
    &["tests"],
    &["tests/.errors"],
    &["tests/.strays"],
    &["tests/.paths"],
    &["tests/.sample"],
    &["tests/.sample", "Acted"],
    &["tests/.sample", "Applied"],
    &["tests/.sample", "Fed"],
    &["tests/.sample", "Handed"],
    &["tests/.sample", "Hub"],
    &["tests/.sample", "Kin"],
    &["tests/.sample", "Lent"],
    &["tests/.sample", "Listed"],
    &["tests/.sample", "Make"],
    &["tests/.sample", "Pair"],
    &["tests/.sample", "Poured"],
    &["tests/.sample", "Sub"],
];

#[test]
fn the_program_shows_the_arrows_the_compiler_printed_for_the_sample_crate() -> Result<ExitCode, Failed> {
    let shown = ASKED.iter().map(|asked| {
        let ran = Command::new(env!("CARGO_BIN_EXE_graph"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .args(asked.iter())
            .output()?;
        let said = [ran.stdout, ran.stderr].map(String::from_utf8);
        let [out, err] = said;
        Ok(format!("$ graph {}\n{:?}\n{}{}", asked.join(" "), ran.status.code(), out?, err?))
    });
    test_failure::Golden::read("tests/shown.txt")?.checked(shown.collect::<Result<String, Failed>>()?)
}
