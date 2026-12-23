mod fixtures;

use std::collections::{BTreeMap, BTreeSet};

use console_ports::{Answer, Argument, Exit, Shown};
use dispatch_derive::Built;
use dispatch_ports::{Built, Call, Lasting, Ran as Spoke};
use failure_derive::Embedded;
use file_ports::{Bytes, Held, Joint, Location, Text};
use json_ports::{Json, JsonFailure};
use lint::{Lint, Root, Stage};
use number_ports::Count;
use scratch_ports::Scratch;
use test_failure::{Embedded, Failed, Passed};
use timer_ports::Timeout;
use toml_derive::Configured;
use toml_ports::Configured;
use transcript_ports::ProjectSlug;
use variant_ports::{Enumerated, Meaning};
use workspace::Holding;

#[derive(Embedded)]
#[embedded("../.lint")]
struct Linted;

#[derive(Embedded)]
#[embedded("read.txt", "pipelines.txt", "runs.txt")]
struct Goldens;

#[derive(strum::Display, Clone, Copy, Debug)]
enum Kept {
    #[strum(to_string = "read.txt")]
    Read,
    #[strum(to_string = "pipelines.txt")]
    Pipelines,
    #[strum(to_string = "runs.txt")]
    Runs,
}

#[derive(Configured, Debug, serde::Deserialize)]
#[configured("cases.toml")]
struct Cases {
    linted: Location,
    workspace: Location,
    rooted: Vec<Text>,
    transcripts: Location,
    home: Location,
    timeout: Timeout,
    command: Text,
    queries: Vec<Text>,
    timed: Vec<Text>,
    runs: Vec<Vec<Text>>,
    scored: Vec<Vec<Text>>,
    hooked: Hooked,
    port: Port,
    ingested: Ingested,
    recalled: Recalled,
}

#[derive(Debug, serde::Deserialize)]
struct Hooked {
    words: Vec<Text>,
    edit: Text,
    garbage: Text,
    unfound: Vec<Text>,
    clean: Vec<Text>,
}

#[derive(Debug, serde::Deserialize)]
struct Port {
    timed: Vec<Text>,
    untimed: Vec<Text>,
    refused: Vec<Text>,
}

#[derive(Debug, serde::Deserialize)]
struct Ingested {
    words: Vec<Text>,
    transcript: Location,
    opened: Text,
    added: Text,
}

#[derive(Debug, serde::Deserialize)]
struct Recalled {
    words: Vec<Text>,
    checked: Vec<Text>,
    transcript: Location,
    record: Location,
    rulings: Location,
    unruled: Text,
    measured: Text,
}

#[derive(Debug, serde::Deserialize)]
struct Timed {
    stage: Stage,
    micros: Count,
    said: Text,
}

#[derive(Debug, serde::Deserialize)]
struct Read {
    ends: Vec<End>,
}

#[derive(Debug, serde::Deserialize)]
struct End {
    read_to: Text,
}

#[derive(derive_more::Display, Debug)]
#[display("--- out\n{shown}--- err\n{complaint}")]
struct Told {
    shown: Shown,
    complaint: Text,
}

#[derive(derive_more::Display, Debug)]
#[display("$ design lint {asked}\n{code:?}\n{told}")]
struct Entry {
    asked: Text,
    code: Exit,
    told: Told,
}

#[derive(Debug)]
struct Placed {
    cases: Cases,
    scratch: Scratch,
}

#[derive(Built, Debug)]
#[built("design")]
struct Design;

impl From<Kept> for Location {
    fn from(kept: Kept) -> Location {
        Location::from(&Text::told(&kept))
    }
}

impl From<Answer> for Told {
    fn from(answer: Answer) -> Told {
        let Answer { shown, complaint, .. } = answer;
        Told { shown, complaint }
    }
}

impl Cases {
    fn ran(&self, words: &[Text]) -> Result<Answer, Failed> {
        let asked: Vec<Argument> = [&self.command].into_iter().chain(words).map(Argument::from).collect();
        let lint = Lint::asked(&asked).ok_or_else(|| Joint::Words.joining(words))?;
        let working = Root::new(self.linted.clone());
        Ok(Answer::from(lint.run(&Held::from(Linted::texts()), &working).map(Answer::from)))
    }

    fn entries(&self, runs: &[Vec<Text>]) -> Result<Text, Failed> {
        let entries = runs.iter().map(|words| {
            let answer = self.ran(words)?;
            Ok(Entry { asked: Joint::Words.joining(words), code: answer.code, told: Told::from(answer) })
        });
        Ok(Joint::Run.joining(entries.collect::<Result<Vec<Entry>, Failed>>()?))
    }
}

impl Placed {
    fn made() -> Result<Placed, Failed> {
        let cases = Cases::configured()?;
        let scratch = Scratch::made()?;
        scratch.holding(&cases.recalled.rulings, &cases.recalled.unruled)?;
        Ok(Placed { cases, scratch })
    }

    fn holding(&self, transcript: &Location, held: &Text) -> Result<Location, Failed> {
        let slug = ProjectSlug::from(&self.scratch.root().join(&self.cases.workspace));
        let kept = self.cases.transcripts.join(Location::from(&Text::told(&slug))).join(transcript);
        Ok(self.scratch.holding(&kept, held)?)
    }

    fn fed(&self, words: &[Text], input: &Text) -> Result<Spoke, Failed> {
        let at = self.scratch.root();
        let home = at.join(&self.cases.home);
        let spoken = self.cases.rooted.iter().chain(words).cloned().collect();
        let call = Call::new(Design::built(), spoken, at, Lasting::Within(self.cases.timeout));
        Ok(Design.ran(call.homed(home).fed(input.clone()))?)
    }

    fn printed(&self, words: &[Text]) -> Result<Text, Failed> {
        let spoke = self.fed(words, &Text::default())?;
        Ok(spoke.succeeded().cloned().ok_or_else(|| Joint::Words.joining(words))?)
    }
}

impl Timed {
    fn told(answer: &Answer) -> Result<Vec<Timed>, JsonFailure> {
        Json::every(&Text::told(&answer.shown)).collect()
    }
}

impl Linted {
    fn texts() -> BTreeMap<Location, Text> {
        Linted::tree().held().map(|held| (held.path, held.text)).collect()
    }
}

#[test]
fn the_design_binary_wires_the_real_ports_reads_its_event_from_standard_input_and_lints() -> Result<Passed, Failed> {
    let placed = Placed::made()?;
    let Hooked { words, edit, garbage, unfound, clean } = &placed.cases.hooked;
    let denied = placed.fed(words, edit)?.succeeded().cloned().filter(|printed| *printed != Text::default());
    let unreadable = match placed.fed(words, garbage)? {
        Spoke::Failed(printed, _complained) => Some(printed),
        Spoke::Succeeded(_) | Spoke::Overdue => None,
    };
    Passed::all([
        Passed::found(denied),
        Passed::equal(&unreadable, &Some(Text::default())),
        Passed::equal(&placed.cases.ran(unfound)?.code, &Exit::Failed),
        Passed::equal(&placed.cases.ran(clean)?.code, &Exit::Clean),
    ])
}

#[test]
fn a_lint_run_reads_the_query_cache_and_every_source_but_a_crate_s_build_output() -> Result<Passed, Failed> {
    let cases = Cases::configured()?;
    Goldens::tree().golden(&Location::from(Kept::Read)).checked(Told::from(cases.ran(&cases.queries)?))
}

#[test]
fn a_lint_run_scores_each_half_of_a_gold_against_the_families_on_its_checkouts() -> Result<Passed, Failed> {
    let cases = Cases::configured()?;
    Goldens::tree().golden(&Location::from(Kept::Pipelines)).checked(cases.entries(&cases.scored)?)
}

#[test]
fn a_timed_run_tells_what_every_stage_of_the_reading_is_and_spent() -> Result<Passed, Failed> {
    let cases = Cases::configured()?;
    let timed = Timed::told(&cases.ran(&cases.timed)?)?;
    let spent = timed.into_iter().filter(|stage| stage.micros > Count::default());
    let told: BTreeSet<(Stage, Text)> = spent.map(|stage| (stage.stage, stage.said)).collect();
    let every = Stage::every().into_iter().map(|stage| (stage, Text::told(&stage.meaning())));
    Passed::equal(&told, &every.collect())
}

#[test]
fn a_lint_run_reads_files_held_as_bytes_as_it_reads_them_held_as_text() -> Result<Passed, Failed> {
    let cases = Cases::configured()?;
    let texts = Linted::texts();
    let bytes: BTreeMap<Location, Bytes> = texts.iter().map(|(path, text)| (path.clone(), Bytes::from(text))).collect();
    let roots: Vec<Argument> = cases.queries.iter().map(Argument::from).collect();
    let lint = Lint::from_args(&roots);
    let working = Root::new(cases.linted);
    let linted = |holding: &Holding| Answer::from(lint.told(holding, &working).map(Answer::from));
    let answer = linted(&Holding::from(bytes));
    Passed::all([
        Passed::equal(&answer, &linted(&Holding::from(texts))),
        Passed::equal(&answer.code, &Exit::Failed),
        Passed::found(Some(answer.complaint).filter(|complaint| *complaint != Text::default())),
    ])
}

#[test]
fn every_lint_run_reads_the_files_its_arguments_name_and_ends_in_its_exit() -> Result<Passed, Failed> {
    let cases = Cases::configured()?;
    let timing = cases.ran(&cases.port.timed)?;
    let untimed = cases.ran(&cases.port.untimed)?;
    let [whole, refused] = [Timed::told(&timing)?, Timed::told(&cases.ran(&cases.port.refused)?)?];
    let ran = whole.into_iter().find(|stage| stage.stage == Stage::Run);
    Passed::all([
        Goldens::tree().golden(&Location::from(Kept::Runs)).checked(cases.entries(&cases.runs)?),
        Passed::found(ran.filter(|stage| stage.micros > Count::default())),
        Passed::found(refused.into_iter().find(|stage| stage.stage == Stage::Find)),
        Passed::equal(&(timing.code, timing.complaint), &(untimed.code, untimed.complaint)),
    ])
}

#[test]
fn the_design_binary_lists_and_resumes_the_transcripts_under_the_home_it_is_given() -> Result<Passed, Failed> {
    let placed = Placed::made()?;
    let Ingested { words, transcript, opened, added } = &placed.cases.ingested;
    let read_to = |written: &Text| -> Result<Vec<Text>, Failed> {
        placed.holding(transcript, written)?;
        let read = Json::read::<Read>(&placed.printed(words)?)?;
        Ok(read.ends.into_iter().map(|end| end.read_to).collect())
    };
    let length = |written: &Text| vec![Text::told(&Count::of(written.as_ref().bytes()))];
    let grown = Joint::Run.joining([opened, added]);
    Passed::all([Passed::equal(&read_to(opened)?, &length(opened)), Passed::equal(&read_to(&grown)?, &length(&grown))])
}

#[test]
fn the_design_binary_measures_a_recall_record_that_then_passes_its_own_check_and_says_what_it_measured()
-> Result<Passed, Failed> {
    let placed = Placed::made()?;
    let Recalled { words, checked, transcript, record, measured, .. } = &placed.cases.recalled;
    placed.holding(transcript, &Text::default())?;
    placed.scratch.holding(record, &placed.printed(words)?)?;
    let held = placed.printed(checked)?;
    Passed::found(Some(held).filter(|said| said.as_ref().contains(measured.as_ref())))
}
