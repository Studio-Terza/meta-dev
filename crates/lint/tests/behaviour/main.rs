use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt::Display;

use console_ports::{Answer, Argument, Exit};
use dispatch_ports::{Call, Ran as Spoke, SystemShell};
use failure_derive::Embedded;
use file_ports::{Bytes, Directory, Disk, Files, Location, Text};
use json_ports::{Json, JsonFailure};
use lint::{Holding, Lint, Root};
use newtype_derive::{Deserialize, Newtype};
use port_core::Run;
use test_failure::{Embedded, Failed, Passed, Scratch};
use timer_ports::Timeout;
use transcript_ports::ProjectSlug;

const WORKSPACE: &str = "work";
const LINTED: &str = "../.lint";

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Spent(u128);

#[derive(Debug, serde::Deserialize)]
struct Timed {
    stage: Text,
    micros: Spent,
    said: Text,
}

const RUNS: [&[&str]; 4] =
    [&["workspace"], &["nowhere", "bad_manifest/notes"], &["workspace/app", "workspace/store-ports"], &["queries"]];

const SCORED: [&[&str]; 3] = [
    &["--pipelines=tune", "pipelines/gold.toml", "pipelines/checkouts"],
    &["--pipelines=test", "pipelines/gold.toml", "pipelines/checkouts"],
    &["--pipelines=test", "pipelines/gold.toml"],
];

#[derive(Embedded)]
#[embedded("../.lint")]
struct Linted;

#[derive(Embedded)]
#[embedded("read.txt", "pipelines.txt", "runs.txt")]
struct Goldens;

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
fn the_design_binary_wires_the_real_ports_reads_its_event_from_standard_input_and_lints() -> Result<Passed, Failed> {
    let manifest = Location::from(env!("CARGO_MANIFEST_DIR"));
    let home = manifest.join("tests/.home");
    let edit = r#"{"cwd":"work","hook_event_name":"PreToolUse","session_id":"s","tool_input":{"command":"sed -i x y"},"tool_name":"Bash"}"#;
    let hooked = ["--workspace", WORKSPACE, "hook", "pre-tool-use"];
    let [fed_edit, fed_garbage] =
        [edit, "not json"].map(|input| Design::fed(&home, &manifest, hooked, Text::from(input)));
    let denied = fed_edit?.succeeded().is_some_and(|printed| *printed != Text::default());
    let unreadable = matches!(fed_garbage?, Spoke::Failed(printed, _complained) if printed == Text::default());
    let linted = ["nowhere", "clean"].map(|root| Linted::ran([root]));
    let codes = linted.into_iter().map(|run| Ok(run?.code)).collect::<Result<Vec<Exit>, Failed>>()?;
    Passed::all([
        Passed::equal(&(denied, unreadable), &(true, true)),
        Passed::equal(&codes, &vec![Exit::Failed, Exit::Clean]),
    ])
}

#[test]
fn a_lint_run_reads_the_query_cache_and_every_source_but_a_crate_s_build_output() -> Result<Passed, Failed> {
    let Answer { shown, complaint, .. } = Linted::ran(["queries"])?;
    Goldens::tree().golden(&Location::from("read.txt")).checked(format_args!("--- out\n{shown}--- err\n{complaint}"))
}

#[test]
fn a_lint_run_scores_each_half_of_a_gold_against_the_families_on_its_checkouts() -> Result<Passed, Failed> {
    let shown = SCORED.iter().map(|said| Linted::shown(*said)).collect::<Result<Vec<Text>, Failed>>()?;
    Goldens::tree().golden(&Location::from("pipelines.txt")).checked(Text::default().separating(shown))
}

#[test]
fn a_timed_run_tells_what_every_stage_of_the_reading_spent() -> Result<Passed, Failed> {
    let timed = Timed::told(&Linted::ran(["--timings", "workspace"])?)?;
    let spent: BTreeSet<&Text> = timed.iter().filter(|stage| stage.micros.0 > 0).map(|stage| &stage.stage).collect();
    let walked = [
        "run", "find", "parse", "visit", "claim", "state", "gather", "read", "resolve", "intern", "afford", "judge",
        "reduce",
    ]
    .map(Text::from);
    let told: Vec<bool> = walked.iter().map(|stage| spent.contains(stage)).collect();
    let parsed = timed.iter().find(|stage| stage.stage == Text::from("parse")).map(|stage| stage.said.to_string());
    Passed::all([
        Passed::equal(&told, &vec![true; walked.len()]),
        Passed::equal(&parsed, &Some("parse each file once".to_owned())),
    ])
}

#[test]
fn a_lint_run_reads_files_held_as_bytes_as_it_reads_them_held_as_text() -> Result<Passed, Failed> {
    let texts: BTreeMap<Location, Text> = Linted::tree().held().map(|held| (held.path, held.text)).collect();
    let bytes: BTreeMap<Location, Bytes> = texts.iter().map(|(path, text)| (path.clone(), Bytes::from(text))).collect();
    let root = Root::new(Location::from(LINTED).join("queries"));
    let linted = |holding: &Holding| Answer::from(Lint::from_args(&[]).told(holding, &root).map(Answer::from));
    let answer = linted(&Holding::from(bytes));
    Passed::all([
        Passed::equal(&answer, &linted(&Holding::from(texts))),
        Passed::equal(&(answer.code, answer.complaint == Text::default()), &(Exit::Failed, false)),
    ])
}

#[test]
fn every_lint_run_reads_the_files_its_arguments_name_and_ends_in_its_exit() -> Result<Passed, Failed> {
    let shown = RUNS.iter().map(|said| Linted::shown(*said)).collect::<Result<Vec<Text>, Failed>>()?;
    let timing = Linted::ran(["--timings", "workspace/store-ports"])?;
    let untimed = Linted::ran(["workspace/store-ports"])?;
    let [whole, refused] = [Timed::told(&timing)?, Timed::told(&Linted::ran(["--timings", "nowhere"])?)?];
    let ran = whole.iter().find(|stage| stage.stage == Text::from("run")).map(|stage| stage.micros.0 > 0);
    let found = refused.iter().any(|stage| stage.stage == Text::from("find"));
    Passed::all([
        Goldens::tree().golden(&Location::from("runs.txt")).checked(Text::default().separating(shown)),
        Passed::equal(&(ran, found), &(Some(true), true)),
        Passed::equal(&(timing.code, timing.complaint), &(untimed.code, untimed.complaint)),
    ])
}

#[test]
fn the_design_binary_lists_and_resumes_the_transcripts_under_the_home_it_is_given() -> Result<Passed, Failed> {
    let scratch = Scratch::made()?;
    let Placed { home, at, transcripts, .. } = Placed::made(&scratch.root())?;
    let session = "11111111-2222-3333-4444-555555555555";
    let said = |uuid: char| {
        format!(
            "{{\"type\":\"user\",\"uuid\":\"{uuid}\",\"parentUuid\":null,\"sessionId\":\"{session}\",\"timestamp\":\"2026-01-01T00:00:0{uuid}Z\",\"origin\":{{\"kind\":\"human\"}},\"message\":{{\"model\":\"claude\",\"content\":\"words\"}}}}\n"
        )
    };
    let transcript = transcripts.join(format!("{session}.jsonl"));
    let [opened, grown]: [String; 2] = ["12", "123"].map(|uuids| uuids.chars().map(said).collect());
    let ingested = |written: &String| -> Result<String, Failed> {
        Disk.write(&transcript, Bytes::from(written))?;
        let ran = Design::fed(&home, &at, ["--workspace", WORKSPACE, "ingest"], Text::default())?;
        Ok(ran.succeeded().ok_or("the transcripts were not ingested")?.to_string())
    };
    let read_to = |written: &String| format!("\"read_to\":\"{}\"", written.len());
    let [first, second] = [ingested(&opened)?, ingested(&grown)?];
    Passed::equal(&[first.contains(&read_to(&opened)), second.contains(&read_to(&grown))], &[true; 2])
}

#[test]
fn the_design_binary_measures_a_recall_record_that_then_passes_its_own_check_and_says_what_it_measured()
-> Result<Passed, Failed> {
    let scratch = Scratch::made()?;
    let Placed { home, at, record, planted, recalled, .. } = Placed::made(&scratch.root())?;
    Disk.write(&planted, Bytes::from("{\"through\":null,\"nodes\":[]}"))?;
    Disk.write(&recalled, Bytes::default())?;
    let measured = Design::fed(&home, &at, ["--workspace", WORKSPACE, "recall"], Text::default())?;
    let measure = measured.succeeded().ok_or("the record was not measured")?;
    Disk.write(&record, Bytes::from(measure))?;
    let checked = Design::fed(&home, &at, ["--workspace", WORKSPACE, "recall", "--check"], Text::default())?;
    let held = checked.succeeded().ok_or("the record does not hold")?.to_string();
    Passed::equal(&held.contains("judged precision 0 per mille"), &true)
}

impl Placed {
    const RECALLED: &'static str = "800f3fae-9070-4428-8bf1-c7b62215cee6.jsonl";

    fn made(scratch: &Location) -> Result<Placed, Failed> {
        let at = scratch.clone();
        let home = at.join("home");
        let workspace = at.join(WORKSPACE);
        let transcripts = home.join(".claude/projects").join(ProjectSlug::from(&workspace).to_string());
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

impl Timed {
    fn told(answer: &Answer) -> Result<Vec<Timed>, JsonFailure> {
        Json::every(&Text::told(&answer.shown)).collect()
    }
}

impl Linted {
    fn ran(words: impl IntoIterator<Item: Display>) -> Result<Answer, Failed> {
        let said = words.into_iter().map(|word| Argument::new(OsString::from(word.to_string())));
        let asked: Vec<Argument> = [Argument::new(OsString::from("lint"))].into_iter().chain(said).collect();
        let lint = Lint::asked(&asked).ok_or("a lint run is asked for by name")?;
        Ok(Answer::from(lint.run(&Disk, &Root::new(Location::from("tests/.lint"))).map(Answer::from)))
    }

    fn shown(words: impl IntoIterator<Item: Display> + Clone) -> Result<Text, Failed> {
        let Answer { shown, complaint, code } = Linted::ran(words.clone())?;
        let asked = Text::from(" ").separating(words);
        Ok(Text::told(&format_args!("$ design lint {asked}\n{code:?}\n--- out\n{shown}--- err\n{complaint}")))
    }
}

impl Design {
    fn fed(
        home: &Location,
        at: &Location,
        words: impl IntoIterator<Item: Display>,
        input: Text,
    ) -> Result<Spoke, Failed> {
        let homed = [format!("HOME={home}"), env!("CARGO_BIN_EXE_design").to_owned()].map(|word| Text::told(&word));
        let spoken = homed.into_iter().chain(words.into_iter().map(|word| Text::told(&word))).collect();
        let call = Call::new(Text::from("env"), spoken, at.clone(), Timeout::new(300)).fed(input);
        Ok(Run::root().port(SystemShell).ask(call)?)
    }
}
