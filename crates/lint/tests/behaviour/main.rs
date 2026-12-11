use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Output, Stdio};

use console_ports::Argument;
use file_ports::{Bytes, Location};
use json_ports::{Json, JsonFailure};
use lint::{Holding, Lint, Root, Verdict};
use newtype::{Deserialize, Display, Newtype};
use test_failure::{Embedded, Failed, Passed, Tree};
use transcript_ports::ProjectSlug;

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
struct Placed {
    home: Spot,
    at: Spot,
    transcripts: Location,
    record: Location,
    planted: Location,
    recalled: Location,
}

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
    let linted = ["nowhere", "tests/.lint/clean"]
        .map(|root| Design::fed(&home, &manifest, &words(&["lint", root]), &Text::default()));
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
    let manifest = Spot(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let home = Spot(manifest.0.join("tests/.home"));
    let arguments = [Text("lint".to_owned()), Text("tests/.lint/queries".to_owned())];
    let ran = Design::fed(&home, &manifest, &arguments, &Text::default())?;
    let shown = format!("--- out\n{}--- err\n{}", String::from_utf8(ran.stdout)?, String::from_utf8(ran.stderr)?);
    Passed::all([test_failure::golden!("tests/behaviour/read.txt").checked(shown)])
}

#[test]
fn the_design_binary_scores_each_half_of_a_gold_against_the_families_on_its_checkouts() -> Result<ExitCode, Failed> {
    let manifest = Spot(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let home = Spot(manifest.0.join("tests/.home"));
    let words = |said: &[&str]| said.iter().map(|word| Text((*word).to_owned())).collect::<Vec<Text>>();
    let shown = SCORED.iter().map(|said| {
        let ran = Design::fed(&home, &manifest, &words(said), &Text::default())?;
        Ok(format!(
            "$ design {}\n{:?}\n--- out\n{}--- err\n{}",
            said.join(" "),
            ran.status.code(),
            String::from_utf8(ran.stdout)?,
            String::from_utf8(ran.stderr)?
        ))
    });
    Passed::all([
        test_failure::golden!("tests/behaviour/pipelines.txt").checked(shown.collect::<Result<String, Failed>>()?)
    ])
}

#[test]
fn a_timed_run_tells_what_every_stage_of_the_reading_spent() -> Result<ExitCode, Failed> {
    let manifest = Spot(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let home = Spot(manifest.0.join("tests/.home"));
    let arguments = [Text("lint".to_owned()), Text("--timings".to_owned()), Text("tests/.lint/workspace".to_owned())];
    let ran = Design::fed(&home, &manifest, &arguments, &Text::default())?;
    let shown = String::from_utf8(ran.stdout)?;
    let timed = Json::every(&shown).collect::<Result<Vec<Timed>, JsonFailure>>()?;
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
        fs::write(&transcript, written)?;
        let asked = ["--workspace", WORKSPACE, "ingest"].map(|word| Text(word.to_owned()));
        Ok(String::from_utf8(Design::fed(&home, &at, &asked, &Text::default())?.stdout)?)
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
    fs::write(&planted, "{\"through\":null,\"nodes\":[]}")?;
    fs::write(&recalled, "")?;
    let ran = |word: &str| {
        let asked: Vec<Text> = ["--workspace", WORKSPACE, "recall", word]
            .iter()
            .filter(|said| !said.is_empty())
            .map(|said| Text((*said).to_owned()))
            .collect();
        Design::fed(&home, &at, &asked, &Text::default())
    };
    let measured = ran("")?;
    fs::write(&record, &measured.stdout)?;
    let held = ran("--check")?;
    let shown = String::from_utf8(held.stdout)?;
    Passed::equal(
        &(measured.status.code(), held.status.code(), shown.contains("judged precision 0 per mille")),
        &(Some(0_i32), Some(0_i32), true),
    )
}

impl Placed {
    const RECALLED: &'static str = "800f3fae-9070-4428-8bf1-c7b62215cee6.jsonl";

    fn made(scratch: &Location) -> Result<Placed, Failed> {
        let at = Spot(PathBuf::from(scratch.as_os_str()));
        let home = Spot(at.0.join("home"));
        let workspace = Location::from(at.0.join(WORKSPACE));
        let slug = ProjectSlug::of(&workspace.to_string_lossy());
        let transcripts = Location::from(home.0.join(".claude/projects")).join(AsRef::<OsStr>::as_ref(&slug));
        let placed = Placed {
            home,
            at,
            record: workspace.join("crates/design/recall.toml"),
            planted: workspace.join(".meta/agents/recall-rulings.json"),
            recalled: transcripts.join(Placed::RECALLED),
            transcripts,
        };
        let made = [placed.transcripts.clone(), workspace.join(".meta/agents"), workspace.join("crates/design")];
        let refused = made.iter().map(fs::create_dir_all).find(Result::is_err);
        refused.transpose()?;
        Ok(placed)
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
