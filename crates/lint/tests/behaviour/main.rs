use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Output, Stdio};

use console_ports::Argument;
use dispatch_ports::{Call, Ran, SystemShell};
use failure_derive::Embedded;
use file_ports::{Bytes, Location};
use json_ports::{Json, JsonFailure};
use lint::{Holding, Lint, Verdict};
use newtype::{Newtype, Wrapping};
use newtype_derive::{Deserialize, Display, Newtype};
use port_core::Run;
use test_failure::{Embedded, Failed, Passed};
use timer_ports::Timeout;

const WORKSPACE: &str = "work";
const LINTED: &str = "../.lint";

#[derive(Newtype, Display, Clone, Debug, Default, PartialEq, Eq)]
struct Text(String);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Spot(PathBuf);

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Named(String);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Spent(u128);

#[derive(Debug, serde::Deserialize)]
struct Timed {
    stage: Named,
    micros: Spent,
    said: Named,
}

const RUNS: [&[&str]; 4] =
    [&["workspace"], &["nowhere", "bad_manifest/notes"], &["workspace/app", "workspace/store-ports"], &["queries"]];

#[derive(Embedded)]
#[embedded("../.lint")]
struct Linted;

#[derive(Debug)]
struct Judged {
    verdict: Verdict,
    out: Text,
    err: Text,
}

#[derive(Debug)]
struct Scratch(Spot);

#[derive(Debug)]
struct Unwritable;

#[derive(Debug)]
struct Design;

#[test]
fn the_design_binary_wires_the_real_ports_reads_its_event_from_standard_input_and_lints() -> Result<ExitCode, Failed> {
    let manifest = Spot(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let home = Spot(manifest.0.join("tests/.home"));
    let edit = r#"{"cwd":"work","hook_event_name":"PreToolUse","session_id":"s","tool_input":{"command":"sed -i x y"},"tool_name":"Bash"}"#;
    let words = |said: &[&str]| said.iter().map(|word| Text((*word).to_owned())).collect::<Vec<Text>>();
    let ran = words(&["--workspace", WORKSPACE, "hook", "pre-tool-use"]);
    let [fed_edit, fed_garbage] =
        [edit, "not json"].map(|input| Design::fed(&home, &manifest, &ran, &Text(input.to_owned())));
    let [denied, unreadable] = [fed_edit?, fed_garbage?];
    let scratch = Scratch::tracked()?;
    let linted = ["nowhere", "tests/.lint/clean"].map(|root| scratch.linted([root]));
    let codes = linted.into_iter().map(|run| Ok(run?.status.code())).collect::<Result<Vec<Option<i32>>, Failed>>()?;
    Passed::all([
        Passed::equal(
            &(denied.status.code(), denied.stdout.is_empty(), unreadable.status.code(), unreadable.stdout.is_empty()),
            &(Some(0_i32), false, Some(1_i32), true),
        ),
        Passed::equal(&codes, &vec![Some(1_i32), Some(0_i32)]),
    ])
}

#[test]
fn the_design_binary_reads_the_query_cache_and_every_source_but_a_crate_s_build_output() -> Result<ExitCode, Failed> {
    let ran = Scratch::tracked()?.linted(["tests/.lint/queries"])?;
    let shown = format!("--- out\n{}--- err\n{}", String::from_utf8(ran.stdout)?, String::from_utf8(ran.stderr)?);
    Passed::all([test_failure::golden!("tests/behaviour/read.txt").checked(shown)])
}

#[test]
fn a_home_directory_in_any_file_git_tracks_is_refused_and_one_in_a_file_it_does_not_track_is_not()
-> Result<ExitCode, Failed> {
    let scratch = Scratch::tracked()?;
    let named = "printf '\\0\\n/%s/someone' Users > leaked.bin; printf '/%s/someone' home > loose.txt";
    let judged = || -> Result<(Option<i32>, String), Failed> {
        let ran = scratch.linted(["tests/.lint/clean"])?;
        Ok((ran.status.code(), String::from_utf8(ran.stderr)?))
    };
    let written = scratch.changed(named)?;
    let untracked = judged()?;
    let added = scratch.changed("git add leaked.bin")?;
    let tracked = judged()?;
    let removed = scratch.changed("rm -rf .git")?;
    let (unsearched, said) = judged()?;
    let refused = format!(
        "leaked.bin:2:/{}/ is under a home directory; what git tracks is published, so name another root\n",
        "Users"
    );
    Passed::all([
        Passed::equal(&[written, added, removed].map(|ran| matches!(ran, Ran::Succeeded(_))), &[true; 3]),
        Passed::equal(&untracked, &(Some(0_i32), String::new())),
        Passed::equal(&tracked, &(Some(1_i32), refused)),
        Passed::equal(&(unsearched, said.contains("cannot search what git tracks")), &(Some(1_i32), true)),
    ])
}

#[test]
fn a_timed_run_tells_what_every_stage_of_the_reading_spent() -> Result<ExitCode, Failed> {
    let ran = Scratch::tracked()?.linted(["--timings", "tests/.lint/workspace"])?;
    let shown = String::from_utf8(ran.stdout)?;
    let timed = Json::every(&shown).collect::<Result<Vec<Timed>, JsonFailure>>()?;
    let spent: BTreeSet<String> =
        timed.iter().filter(|stage| *stage.micros.inner() > 0).map(|stage| stage.stage.inner().clone()).collect();
    let walked = ["run", "find", "parse", "visit", "claim", "gather", "reduce"];
    let told: Vec<bool> = walked.iter().map(|stage| spent.contains(*stage)).collect();
    let parsed = timed.iter().find(|stage| stage.stage.inner() == "parse").map(|stage| stage.said.inner().clone());
    Passed::all([
        Passed::equal(&told, &vec![true; walked.len()]),
        Passed::equal(&parsed, &Some("parse each file once".to_owned())),
    ])
}

#[test]
fn a_lint_run_reads_files_held_as_bytes_as_it_reads_them_held_as_text() -> Result<ExitCode, Failed> {
    let bytes: BTreeMap<Location, Bytes> =
        Linted::files().into_iter().map(|(path, text)| (path, Bytes::from(text.read()))).collect();
    let root = Location::from(LINTED).join("queries");
    let linted = |holding: &Holding| {
        let mut err = Vec::new();
        let verdict = Lint::from_args(&[]).verdict(holding, &root, &mut Vec::new(), &mut err);
        (verdict, err)
    };
    let (verdict, err) = linted(&Holding::from(bytes));
    Passed::all([
        Passed::equal(&(verdict, err.clone()), &linted(&Holding::from(Linted::files()))),
        Passed::equal(&(verdict, err.is_empty()), &(Verdict::Violations, false)),
    ])
}

#[test]
fn every_lint_run_reads_the_files_its_arguments_name_and_ends_in_its_verdict() -> Result<ExitCode, Failed> {
    let words = |said: &[&str]| said.iter().map(|word| Text((*word).to_owned())).collect::<Vec<Text>>();
    let shown = RUNS.iter().map(|arguments| {
        let spoken = words(arguments);
        Ok(Linted::ran(&spoken)?.shown(&spoken).0)
    });
    let golden = test_failure::golden!("tests/behaviour/runs.txt").checked(shown.collect::<Result<String, Failed>>()?);
    let timing = Linted::ran(&words(&["--timings", "workspace/store-ports"]))?;
    let untimed = Linted::ran(&words(&["workspace/store-ports"]))?;
    let [timed, failed] = [timing.out, Linted::ran(&words(&["--timings", "nowhere"]))?.out];
    let mut err = Vec::new();
    let clean = Location::from(LINTED).join("clean");
    let timings = [Argument::new(OsString::from("--timings"))];
    let held = Holding::from(Linted::files());
    let unwritten = Lint::from_args(&timings).verdict(&held, &clean, &mut Unwritable, &mut err);
    let staged = |told: &str| Json::every(told).collect::<Result<Vec<Timed>, JsonFailure>>();
    let [whole, refused] = [staged(&timed.0)?, staged(&failed.0)?];
    let ran = whole.iter().find(|stage| stage.stage.inner() == "run").map(|stage| *stage.micros.inner() > 0);
    let found = refused.iter().any(|stage| stage.stage.inner() == "find");
    Passed::all([
        golden,
        Passed::equal(&(ran, found), &(Some(true), true)),
        Passed::equal(&(timing.verdict, timing.err), &(untimed.verdict, untimed.err)),
        Passed::equal(
            &(unwritten, String::from_utf8(err)?),
            &(Verdict::Refused, "cannot write the output: refused\n".to_owned()),
        ),
    ])
}

impl Linted {
    fn ran(arguments: &[Text]) -> Result<Judged, Failed> {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let asked: Vec<Argument> = ["lint"]
            .into_iter()
            .chain(arguments.iter().map(|word| word.0.as_str()))
            .map(|word| Argument::new(OsString::from(word)))
            .collect();
        let lint = Lint::asked(&asked).ok_or("a lint run is asked for by name")?;
        let held = Holding::from(Linted::files());
        let verdict = lint.verdict(&held, &Location::from(LINTED), &mut out, &mut err);
        Ok(Judged { verdict, out: Text(String::from_utf8(out)?), err: Text(String::from_utf8(err)?) })
    }
}

impl Judged {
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

impl Scratch {
    const TRACKED: &'static str =
        "made=$(mktemp -d) && cp -R tests \"$made\" && cd \"$made\" && git init -q && git add . && printf %s \"$made\"";

    fn tracked() -> Result<Scratch, Failed> {
        let run = Run::root();
        let shell = run.port(SystemShell);
        let from = Location::from(env!("CARGO_MANIFEST_DIR"));
        let Ran::Succeeded(made) = shell.ask(Scratch::told(Scratch::TRACKED, from))? else {
            return Err("a scratch repository to lint".into());
        };
        Ok(Scratch(Spot(PathBuf::from(made.read()))))
    }

    fn told(script: impl fmt::Display, directory: Location) -> Call {
        Call::new("sh", vec!["-c".to_owned(), script.to_string()], directory, Timeout::new(10))
    }

    fn changed(&self, script: impl fmt::Display) -> Result<Ran, Failed> {
        let run = Run::root();
        Ok(run.port(SystemShell).ask(Scratch::told(script, Location::new(self.0.0.as_os_str())))?)
    }

    fn linted(&self, arguments: impl IntoIterator<Item = impl fmt::Display>) -> Result<Output, Failed> {
        let spelled = arguments.into_iter().map(|word| Text(word.to_string()));
        let words: Vec<Text> = [Text("lint".to_owned())].into_iter().chain(spelled).collect();
        Design::fed(&Spot(self.0.0.join("tests/.home")), &self.0, &words, &Text::default())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _removed = self.changed("rm -rf \"$PWD\"");
    }
}

impl Design {
    fn fed(home: &Spot, at: &Spot, arguments: &[Text], input: &Text) -> Result<Output, Failed> {
        let child = Command::new(env!("CARGO_BIN_EXE_design"))
            .env("HOME", &home.0)
            .env("PWD", &at.0)
            .current_dir(&at.0)
            .args(arguments.iter().map(|word| &word.0))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        Write::write_all(&mut child.stdin.as_ref().ok_or("the child's stdin is not piped")?, input.0.as_bytes())?;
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
