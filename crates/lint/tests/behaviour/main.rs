use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::process::{Command, ExitCode, Output, Stdio};

use console_ports::{Argument, Shown};
use file_ports::{Disk, Location};
use lint::{Lint, Root, Verdict};
use newtype::{Display, Newtype};
use tempfile::TempDir;
use test_failure::{Failed, Passed};
use transcript_ports::ProjectSlug;

const WORKSPACE: &str = "work";

#[derive(Newtype, Display, Clone, Debug, Default, PartialEq, Eq)]
struct Text(String);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Spot(PathBuf);

const RUNS: [&[&str]; 5] = [
    &["workspace"],
    &["nowhere", "bad_manifest/notes"],
    &["workspace/app", "workspace/store-ports"],
    &["queries"],
    &["--goldens", "workspace"],
];

#[derive(Debug)]
struct Fixtures(Spot);

#[derive(Debug)]
struct Ran {
    verdict: Verdict,
    out: Text,
    err: Text,
}

#[derive(Debug)]
struct Unwritable;

#[derive(Debug)]
struct Design;

#[test]
fn the_design_binary_wires_the_real_ports_reads_its_event_from_standard_input_and_lints() -> Result<ExitCode, Failed> {
    let home = TempDir::new()?;
    let place = Spot(home.path().to_path_buf());
    let slug = ProjectSlug::of(&home.path().join(WORKSPACE).to_string_lossy());
    fs::create_dir_all(home.path().join(".claude/projects").join(AsRef::<OsStr>::as_ref(&slug)))?;
    fs::create_dir_all(home.path().join(WORKSPACE))?;
    let edit = r#"{"cwd":"work","hook_event_name":"PreToolUse","session_id":"s","tool_input":{"command":"sed -i x y"},"tool_name":"Bash"}"#;
    let words = |said: &[&str]| said.iter().map(|word| Text((*word).to_owned())).collect::<Vec<Text>>();
    let ran = words(&["--workspace", WORKSPACE, "hook", "pre-tool-use"]);
    let [fed_edit, fed_garbage] =
        [edit, "not json"].map(|input| Design::fed(&place, &place, &ran, &Text(input.to_owned())));
    let [denied, unreadable] = [fed_edit?, fed_garbage?];
    assert_eq!(
        (denied.status.code(), denied.stdout.is_empty(), unreadable.status.code(), unreadable.stdout.is_empty()),
        (Some(0_i32), false, Some(1_i32), true)
    );
    Design::fed(&place, &place, &words(&["--workspace", WORKSPACE, "hook", "--install"]), &Text::default())?;
    let settings = fs::read_to_string(home.path().join(WORKSPACE).join(".claude/settings.local.json"))?;
    let user = fs::metadata(home.path())?.uid();
    let manifest = Spot(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let linted = ["nowhere", "tests/.lint/clean"]
        .map(|root| Design::fed(&place, &manifest, &words(&["lint", root]), &Text::default()));
    let codes = linted.into_iter().map(|run| Ok(run?.status.code())).collect::<Result<Vec<Option<i32>>, Failed>>()?;
    Passed::all([
        Passed::equal(
            &settings.contains(Shown::said(format_args!("--harness \\\"/private/tmp/claude-{user}\\\"")).read()),
            &true,
        ),
        Passed::equal(&codes, &vec![Some(1_i32), Some(0_i32)]),
    ])
}

#[test]
fn every_lint_run_reads_the_disk_as_its_arguments_say_and_ends_in_its_verdict() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures(Spot(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/.lint")));
    let words = |said: &[&str]| said.iter().map(|word| Text((*word).to_owned())).collect::<Vec<Text>>();
    let shown = RUNS.iter().map(|arguments| {
        let spoken = words(arguments);
        Ok(fixtures.ran(&spoken)?.shown(&spoken).0)
    });
    let golden = test_failure::golden!("tests/behaviour/runs.txt").checked(shown.collect::<Result<String, Failed>>()?);
    let timing = fixtures.ran(&words(&["--timings", "workspace/store-ports"]))?;
    let untimed = fixtures.ran(&words(&["workspace/store-ports"]))?;
    let [timed, failed] = [timing.out, fixtures.ran(&words(&["--timings", "nowhere"]))?.out];
    let mut err = Vec::new();
    let clean = fixtures.0.0.join("clean");
    let unwritten = Lint::from_args(&[]).verdict(&Disk, &Root::new(Location::from(clean)), &mut Unwritable, &mut err);
    Passed::all([
        golden,
        Passed::equal(
            &[timed.0.contains("run:"), timed.0.contains(" 0  run:"), failed.0.contains("find:")],
            &[true, false, true],
        ),
        Passed::equal(&(timing.verdict, timing.err), &(untimed.verdict, untimed.err)),
        Passed::equal(
            &(unwritten, String::from_utf8(err)?),
            &(Verdict::Refused, "cannot write the output: refused\n".to_owned()),
        ),
    ])
}

impl Fixtures {
    fn ran(&self, arguments: &[Text]) -> Result<Ran, Failed> {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let asked: Vec<Argument> = ["lint"]
            .into_iter()
            .chain(arguments.iter().map(|word| word.0.as_str()))
            .map(|word| Argument::new(OsString::from(word)))
            .collect();
        let lint = Lint::asked(&asked).ok_or("a lint run is asked for by name")?;
        let verdict = lint.verdict(&Disk, &Root::new(Location::from(self.0.0.clone())), &mut out, &mut err);
        Ok(Ran { verdict, out: Text(String::from_utf8(out)?), err: Text(String::from_utf8(err)?) })
    }
}

impl Ran {
    fn shown(&self, arguments: &[Text]) -> Text {
        let spoken: Vec<&str> = arguments.iter().map(|word| word.0.as_str()).collect();
        Text(format!(
            "$ design lint {}\n{:?}\n--- out\n{}--- err\n{}",
            spoken.join(" "),
            self.verdict,
            self.out,
            self.err
        ))
    }
}

impl Design {
    fn fed(home: &Spot, at: &Spot, arguments: &[Text], input: &Text) -> Result<Output, Failed> {
        let mut child = Command::new(env!("CARGO_BIN_EXE_design"))
            .env("HOME", &home.0)
            .env("PWD", &at.0)
            .current_dir(&at.0)
            .args(arguments.iter().map(|word| &word.0))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        child.stdin.take().ok_or("the child's stdin is not piped")?.write_all(input.0.as_bytes())?;
        Ok(child.wait_with_output()?)
    }
}

impl Write for Unwritable {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("refused"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
