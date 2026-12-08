use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

use console_ports::Argument;
use dispatch_ports::{Call, Code, Complained, Ended, Printed, SystemShell};
use file_ports::{Bytes, Location};
use lint::{Holding, Lint, Root, Verdict};
use newtype::{Display, Newtype};
use port_core::Run;
use test_failure::{Embedded, Failed, Passed, Tree};
use timer_ports::Timeout;

const WORKSPACE: &str = "work";
const LINTED: &str = "../.lint";

#[derive(Newtype, Display, Clone, Debug, Default, PartialEq, Eq)]
struct Text(String);

#[derive(Debug)]
struct Heard {
    ended: Option<Ended>,
    out: Printed,
    err: Complained,
}

const RUNS: [&[&str]; 4] =
    [&["workspace"], &["nowhere", "bad_manifest/notes"], &["workspace/app", "workspace/store-ports"], &["queries"]];

const SCORED: [&[&str]; 3] = [
    &["lint", "--pipelines=tune", "tests/.lint/pipelines/gold.toml", "tests/.lint/pipelines/checkouts"],
    &["lint", "--pipelines=test", "tests/.lint/pipelines/gold.toml", "tests/.lint/pipelines/checkouts"],
    &["lint", "--pipelines=test", "tests/.lint/pipelines/gold.toml"],
];

#[derive(Debug)]
struct Fixtures(Tree);

#[derive(Embedded)]
#[embedded("../.lint")]
struct Linted;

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
    let manifest = Location::from(env!("CARGO_MANIFEST_DIR"));
    let home = manifest.join("tests/.home");
    let edit = r#"{"cwd":"work","hook_event_name":"PreToolUse","session_id":"s","tool_input":{"command":"sed -i x y"},"tool_name":"Bash"}"#;
    let words = |said: &[&str]| said.iter().map(|word| Text((*word).to_owned())).collect::<Vec<Text>>();
    let ran = words(&["--workspace", WORKSPACE, "hook", "pre-tool-use"]);
    let [fed_edit, fed_garbage] =
        [edit, "not json"].map(|input| Design::fed(&home, &manifest, &ran, &Text(input.to_owned())));
    let [denied, unreadable] = [fed_edit?, fed_garbage?];
    let linted = ["nowhere", "tests/.lint/clean"]
        .map(|root| Design::fed(&home, &manifest, &words(&["lint", root]), &Text::default()));
    let codes = linted.into_iter().map(|run| Ok(run?.ended)).collect::<Result<Vec<Option<Ended>>, Failed>>()?;
    let [clean, dirty] = [0_i32, 1_i32].map(|code| Some(Ended::Coded(Code::new(code))));
    Passed::all([
        Passed::equal(
            &(denied.ended, denied.out.read().is_empty(), unreadable.ended, unreadable.out.read().is_empty()),
            &(clean, false, dirty, true),
        ),
        Passed::equal(&codes, &vec![dirty, clean]),
    ])
}

#[test]
fn the_design_binary_reads_the_query_cache_and_every_source_but_a_crate_s_build_output() -> Result<ExitCode, Failed> {
    let manifest = Location::from(env!("CARGO_MANIFEST_DIR"));
    let home = manifest.join("tests/.home");
    let arguments = [Text("lint".to_owned()), Text("tests/.lint/queries".to_owned())];
    let ran = Design::fed(&home, &manifest, &arguments, &Text::default())?;
    let shown = format!("--- out\n{}--- err\n{}", ran.out, ran.err);
    Passed::all([test_failure::golden!("tests/behaviour/read.txt").checked(shown)])
}

#[test]
fn the_design_binary_scores_each_half_of_a_gold_against_the_families_on_its_checkouts() -> Result<ExitCode, Failed> {
    let manifest = Location::from(env!("CARGO_MANIFEST_DIR"));
    let home = manifest.join("tests/.home");
    let words = |said: &[&str]| said.iter().map(|word| Text((*word).to_owned())).collect::<Vec<Text>>();
    let shown = SCORED.iter().map(|said| {
        let ran = Design::fed(&home, &manifest, &words(said), &Text::default())?;
        Ok(format!("$ design {}\n{:?}\n--- out\n{}--- err\n{}", said.join(" "), ran.ended, ran.out, ran.err))
    });
    Passed::all([
        test_failure::golden!("tests/behaviour/pipelines.txt").checked(shown.collect::<Result<String, Failed>>()?)
    ])
}

#[test]
fn a_lint_run_reads_files_held_as_bytes_as_it_reads_them_held_as_text() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures(Linted::tree());
    let bytes: BTreeMap<Location, Bytes> =
        fixtures.0.files().iter().map(|(path, text)| (path.clone(), Bytes::from(text.read()))).collect();
    let root = Root::new(Location::from(LINTED).join("queries"));
    let linted = |holding: &Holding| {
        let mut err = Vec::new();
        let verdict = Lint::from_args(&[]).verdict(holding, &root, &mut Vec::new(), &mut err);
        (verdict, err)
    };
    let (verdict, err) = linted(&Holding::from(bytes));
    Passed::all([
        Passed::equal(&(verdict, err.clone()), &linted(&fixtures.held())),
        Passed::equal(&(verdict, err.is_empty()), &(Verdict::Violations, false)),
    ])
}

#[test]
fn every_lint_run_reads_the_files_its_arguments_name_and_ends_in_its_verdict() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures(Linted::tree());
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
    let clean = Root::new(Location::from(LINTED).join("clean"));
    let timings = [Argument::new(OsString::from("--timings"))];
    let unwritten = Lint::from_args(&timings).verdict(&fixtures.held(), &clean, &mut Unwritable, &mut err);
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
        let verdict = lint.verdict(&self.held(), &Root::new(Location::from(LINTED)), &mut out, &mut err);
        Ok(Ran { verdict, out: Text(String::from_utf8(out)?), err: Text(String::from_utf8(err)?) })
    }

    fn held(&self) -> Holding {
        Holding::from(self.0.files().clone())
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
    const SECONDS: u32 = 120;

    fn fed(home: &Location, at: &Location, arguments: &[Text], input: &Text) -> Result<Heard, Failed> {
        let spoken = arguments.iter().map(|word| word.0.clone()).collect();
        let call = Call::new(env!("CARGO_BIN_EXE_design"), spoken, at.clone(), Timeout::new(Design::SECONDS));
        let ran = Run::root().port(SystemShell).ask(call.homed(home.clone()).fed(input.0.clone()))?;
        Ok(Heard::from(ran))
    }
}

impl From<dispatch_ports::Ran> for Heard {
    fn from(ran: dispatch_ports::Ran) -> Heard {
        match ran {
            dispatch_ports::Ran::Succeeded(out, err) => Heard { ended: Some(Ended::Coded(Code::new(0))), out, err },
            dispatch_ports::Ran::Failed(out, err, ended) => Heard { ended: Some(ended), out, err },
            dispatch_ports::Ran::Overdue => Heard { ended: None, out: Printed::default(), err: Complained::default() },
        }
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
