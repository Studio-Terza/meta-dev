use std::fmt;
use std::io::Write;
use std::process::{Command, ExitCode, Stdio};

use dispatch_ports::{Call, Ran, SystemShell};
use file_ports::Location;
use port_core::Run;
use test_failure::{Failed, Newtype, Passed};
use timer_ports::Timeout;

const HOOKED: [&str; 4] = ["--workspace", "work", "hook", "pre-tool-use"];
const CLEAN: [&str; 2] = ["lint", "tests/.lint/clean"];
const STALE: [&str; 2] = ["lint", "tests/.lint/queries"];
const RECORDED: [&str; 3] = ["lint", "--record-queries", "tests/.lint/queries"];
const EDIT: &str = r#"{"cwd":"work","hook_event_name":"PreToolUse","session_id":"s","tool_input":{"command":"rm $x"},"tool_name":"Bash"}"#;

#[derive(Debug)]
struct Scratch {
    made: Location,
}

#[test]
fn the_design_binary_reads_its_event_from_standard_input_and_lints() -> Result<ExitCode, Failed> {
    let scratch = Scratch::tracked()?;
    let denied = scratch.design(&HOOKED, EDIT)?;
    let unread = scratch.design(&HOOKED, "not json")?;
    let shown = [&STALE[..], &RECORDED, &STALE].map(|asked| scratch.design(asked, ""));
    let queries = shown.into_iter().collect::<Result<String, Failed>>()?;
    let nowhere = scratch.design(&["lint", "nowhere"], "")?;
    Passed::all([
        test_failure::golden!("tests/behaviour/ran.txt").checked([denied, unread, queries].concat()),
        Passed::equal(&nowhere.contains("lint nowhere\nSome(1)\n"), &true),
    ])
}

#[test]
fn a_home_directory_in_any_file_git_tracks_is_refused_and_one_in_a_file_it_does_not_track_is_not()
-> Result<ExitCode, Failed> {
    let scratch = Scratch::tracked()?;
    scratch.changed("printf '\\0\\n/%s/someone' Users > leaked.bin; printf '/%s/someone' home > loose.txt")?;
    let untracked = scratch.design(&CLEAN, "")?;
    scratch.changed("git add leaked.bin")?;
    let tracked = scratch.design(&CLEAN, "")?;
    scratch.changed("mv .git gone")?;
    let unsearched = scratch.design(&CLEAN, "")?;
    let refused = format!("Some(1)\nleaked.bin:2:/{}/ is under a home directory", "Users");
    Passed::all([
        Passed::equal(&untracked, &format!("$ design {}\nSome(0)\n", CLEAN.join(" "))),
        Passed::equal(&(tracked.contains(&refused), &tracked), &(true, &tracked)),
        Passed::equal(&unsearched.contains("Some(1)\ncannot search what git tracks"), &true),
    ])
}

impl Scratch {
    const TRACKED: &'static str =
        "made=$(mktemp -d) && cp -R tests \"$made\" && cd \"$made\" && git init -q && git add . && printf %s \"$made\"";

    fn tracked() -> Result<Scratch, Failed> {
        match Scratch::told(Scratch::TRACKED, Location::from(env!("CARGO_MANIFEST_DIR")))? {
            Ran::Succeeded(made) => Ok(Scratch { made: Location::from(made.to_string()) }),
            Ran::Failed(..) | Ran::Overdue => Err("no scratch repository was made".into()),
        }
    }

    fn told(script: impl fmt::Display, directory: Location) -> Result<Ran, Failed> {
        let words = vec!["-c".to_owned(), script.to_string()];
        Ok(Run::root().port(SystemShell).ask(Call::new("sh", words, directory, Timeout::new(10)))?)
    }

    fn changed(&self, script: impl fmt::Display) -> Result<Ran, Failed> {
        Scratch::told(script, self.made.clone())
    }

    fn design(&self, arguments: &[&str], input: &str) -> Result<String, Failed> {
        let child = Command::new(env!("CARGO_BIN_EXE_design"))
            .env("PWD", self.made.display().to_string())
            .current_dir(self.made.display().to_string())
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        Write::write_all(&mut child.stdin.as_ref().ok_or("the child's stdin is not piped")?, input.as_bytes())?;
        let ran = child.wait_with_output()?;
        let [out, err] = [ran.stdout, ran.stderr].map(String::from_utf8);
        Ok(format!("$ design {}\n{:?}\n{}{}", arguments.join(" "), ran.status.code(), out?, err?))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _removed = Scratch::told(format_args!("rm -rf -- '{}'", self.made.display()), Location::from("/"));
    }
}
