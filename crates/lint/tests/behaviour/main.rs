use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::process::ExitCode;

use console_ports::{Argument, Shown};
use dispatch_ports::{Call, Ran as Spoke, SystemShell};
use failure_derive::Embedded;
use file_ports::{Bytes, Directory, Disk, Files, Location};
use json_ports::{Json, JsonFailure};
use lint::{Holding, Lint, Root, Verdict};
use newtype_derive::{Deserialize, Display, Newtype};
use port_core::Run;
use test_failure::{Embedded, Failed, Passed, Tree};
use timer_ports::Timeout;
use transcript_ports::ProjectSlug;

const WORKSPACE: &str = "work";
const LINTED: &str = "../.lint";

#[derive(Newtype, Display, Clone, Debug, Default, PartialEq, Eq)]
struct Text(String);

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

const SCORED: [&[&str]; 3] = [
    &["--pipelines=tune", "pipelines/gold.toml", "pipelines/checkouts"],
    &["--pipelines=test", "pipelines/gold.toml", "pipelines/checkouts"],
    &["--pipelines=test", "pipelines/gold.toml"],
];

#[derive(Debug)]
struct Fixtures(Tree);

#[derive(Embedded)]
#[embedded("../.lint")]
struct Linted;

#[derive(Embedded)]
#[embedded("read.txt", "pipelines.txt", "runs.txt")]
struct Goldens;

#[derive(Debug)]
struct Ran {
    verdict: Verdict,
    out: Text,
    err: Text,
}

#[derive(Debug)]
struct Unwritable;

#[derive(Debug)]
struct Placed {
    home: Location,
    at: Location,
    transcripts: Location,
    record: Location,
    planted: Location,
    recalled: Location,
}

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
    let denied = fed_edit?.succeeded().is_some_and(|printed| !printed.read().is_empty());
    let unreadable = matches!(fed_garbage?, Spoke::Failed(printed, _complained) if printed.read().is_empty());
    let fixtures = Fixtures(Linted::tree());
    let linted = ["nowhere", "clean"].map(|root| fixtures.ran(&words(&[root])));
    let codes = linted.into_iter().map(|run| Ok(run?.verdict)).collect::<Result<Vec<Verdict>, Failed>>()?;
    Passed::all([
        Passed::equal(&(denied, unreadable), &(true, true)),
        Passed::equal(&codes, &vec![Verdict::Refused, Verdict::Clean]),
    ])
}

#[test]
fn a_lint_run_reads_the_query_cache_and_every_source_but_a_crate_s_build_output() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures(Linted::tree());
    let ran = fixtures.ran(&[Text("queries".to_owned())])?;
    let shown = format!("--- out\n{}--- err\n{}", ran.out, ran.err);
    Passed::all([Goldens::tree().golden(&Location::from("read.txt")).checked(shown)])
}

#[test]
fn a_lint_run_scores_each_half_of_a_gold_against_the_families_on_its_checkouts() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures(Linted::tree());
    let words = |said: &[&str]| said.iter().map(|word| Text((*word).to_owned())).collect::<Vec<Text>>();
    let shown = SCORED.iter().map(|said| {
        let spoken = words(said);
        Ok(fixtures.ran(&spoken)?.shown(&spoken).read().to_owned())
    });
    Passed::all([Goldens::tree()
        .golden(&Location::from("pipelines.txt"))
        .checked(shown.collect::<Result<String, Failed>>()?)])
}

#[test]
fn a_timed_run_tells_what_every_stage_of_the_reading_spent() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures(Linted::tree());
    let arguments = [Text("--timings".to_owned()), Text("workspace".to_owned())];
    let ran = fixtures.ran(&arguments)?;
    let timed = Json::every(&ran.out.0).collect::<Result<Vec<Timed>, JsonFailure>>()?;
    let spent: BTreeSet<String> =
        timed.iter().filter(|stage| stage.micros.0 > 0).map(|stage| stage.stage.0.clone()).collect();
    let walked = [
        "run", "find", "parse", "visit", "claim", "state", "gather", "read", "resolve", "intern", "afford", "judge",
        "reduce",
    ];
    let told: Vec<bool> = walked.iter().map(|stage| spent.contains(*stage)).collect();
    let parsed = timed.iter().find(|stage| stage.stage.0 == "parse").map(|stage| stage.said.0.clone());
    Passed::all([
        Passed::equal(&told, &vec![true; walked.len()]),
        Passed::equal(&parsed, &Some("parse each file once".to_owned())),
    ])
}

#[test]
fn a_lint_run_reads_files_held_as_bytes_as_it_reads_them_held_as_text() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures(Linted::tree());
    let bytes: BTreeMap<Location, Bytes> =
        fixtures.0.held().map(|held| (held.path, Bytes::from(held.text.read()))).collect();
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
        Ok(fixtures.ran(&spoken)?.shown(&spoken).read().to_owned())
    });
    let golden =
        Goldens::tree().golden(&Location::from("runs.txt")).checked(shown.collect::<Result<String, Failed>>()?);
    let timing = fixtures.ran(&words(&["--timings", "workspace/store-ports"]))?;
    let untimed = fixtures.ran(&words(&["workspace/store-ports"]))?;
    let [timed, failed] = [timing.out, fixtures.ran(&words(&["--timings", "nowhere"]))?.out];
    let mut err = Vec::new();
    let clean = Root::new(Location::from(LINTED).join("clean"));
    let timings = [Argument::new(OsString::from("--timings"))];
    let unwritten = Lint::from_args(&timings).verdict(&fixtures.held(), &clean, &mut Unwritable, &mut err);
    let staged = |told: &str| Json::every(told).collect::<Result<Vec<Timed>, JsonFailure>>();
    let [whole, refused] = [staged(&timed.0)?, staged(&failed.0)?];
    let ran = whole.iter().find(|stage| stage.stage.0 == "run").map(|stage| stage.micros.0 > 0);
    let found = refused.iter().any(|stage| stage.stage.0 == "find");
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

#[test]
fn the_design_binary_lists_and_resumes_the_transcripts_under_the_home_it_is_given() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let Placed { home, at, transcripts, .. } = Placed::made(&Location::from(scratch.path()))?;
    let session = "11111111-2222-3333-4444-555555555555";
    let said = |uuid: &str| {
        format!(
            "{{\"type\":\"user\",\"uuid\":\"{uuid}\",\"parentUuid\":null,\"sessionId\":\"{session}\",\"timestamp\":\"2026-01-01T00:00:0{uuid}Z\",\"origin\":{{\"kind\":\"human\"}},\"message\":{{\"model\":\"claude\",\"content\":\"words\"}}}}\n"
        )
    };
    let transcript = transcripts.join(format!("{session}.jsonl"));
    let [opened, grown]: [String; 2] =
        ["12", "123"].map(|uuids| uuids.chars().map(|uuid| said(&uuid.to_string())).collect());
    let ingested = |written: &String| -> Result<String, Failed> {
        Disk.write(&transcript, Bytes::from(written.as_str()))?;
        let asked = ["--workspace", WORKSPACE, "ingest"].map(|word| Text(word.to_owned()));
        let printed = Design::fed(&home, &at, &asked, &Text::default())?.printed();
        Ok(printed.ok_or("the transcripts were not ingested")?.read().to_owned())
    };
    let read_to = |written: &String| format!("\"read_to\":\"{}\"", written.len());
    let [first, second] = [ingested(&opened)?, ingested(&grown)?];
    Passed::equal(&[first.contains(&read_to(&opened)), second.contains(&read_to(&grown))], &[true; 2])
}

#[test]
fn the_design_binary_measures_a_recall_record_that_then_passes_its_own_check_and_says_what_it_measured()
-> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let Placed { home, at, record, planted, recalled, .. } = Placed::made(&Location::from(scratch.path()))?;
    Disk.write(&planted, Bytes::from("{\"through\":null,\"nodes\":[]}"))?;
    Disk.write(&recalled, Bytes::default())?;
    let ran = |word: &str| {
        let asked: Vec<Text> = ["--workspace", WORKSPACE, "recall", word]
            .iter()
            .filter(|said| !said.is_empty())
            .map(|said| Text((*said).to_owned()))
            .collect();
        Design::fed(&home, &at, &asked, &Text::default())
    };
    let measured = ran("")?.printed().ok_or("the record was not measured")?;
    Disk.write(&record, Bytes::from(measured.read()))?;
    let held = ran("--check")?.printed().ok_or("the record does not hold")?;
    Passed::equal(&held.read().contains("judged precision 0 per mille"), &true)
}

impl Placed {
    const RECALLED: &'static str = "800f3fae-9070-4428-8bf1-c7b62215cee6.jsonl";

    fn made(scratch: &Location) -> Result<Placed, Failed> {
        let at = scratch.clone();
        let home = at.join("home");
        let workspace = at.join(WORKSPACE);
        let slug = ProjectSlug::of(&workspace.to_string_lossy());
        let transcripts = home.join(".claude/projects").join(AsRef::<OsStr>::as_ref(&slug));
        let placed = Placed {
            home,
            at,
            record: workspace.join("crates/design/recall.toml"),
            planted: workspace.join(".meta/agents/recall-rulings.json"),
            recalled: transcripts.join(Placed::RECALLED),
            transcripts,
        };
        let wanted = [placed.transcripts.clone(), workspace.join(".meta/agents"), workspace.join("crates/design")];
        let made: Vec<Directory> = wanted.iter().map(|path| Disk.create_directories(path)).collect::<Result<_, _>>()?;
        made.first().map(|_made| placed).ok_or("no directory was made".into())
    }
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
        let texts: BTreeMap<Location, file_ports::Text> = self.0.held().map(|held| (held.path, held.text)).collect();
        Holding::from(texts)
    }
}

impl Ran {
    fn shown(&self, arguments: &[Text]) -> Shown {
        let spoken: Vec<&str> = arguments.iter().map(|word| word.0.as_str()).collect();
        Shown::said(format!(
            "$ design lint {}\n{:?}\n--- out\n{}--- err\n{}",
            spoken.join(" "),
            self.verdict,
            self.out,
            self.err
        ))
    }
}

impl Design {
    fn fed(home: &Location, at: &Location, arguments: &[Text], input: &Text) -> Result<Spoke, Failed> {
        let homed = [format!("HOME={}", home.display()), env!("CARGO_BIN_EXE_design").to_owned()];
        let spoken = homed.into_iter().chain(arguments.iter().map(|word| word.0.clone())).collect();
        let call = Call::new("env", spoken, at.clone(), Timeout::new(300)).fed(input.0.clone());
        let run = Run::root();
        Ok(run.port(SystemShell).ask(call)?)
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
