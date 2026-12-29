use std::ffi::OsStr;
use std::num::ParseIntError;
use std::time::Duration;

use dispatch_ports::{Printed, Ran, Unanswered};
use file_ports::Location;
use gh_ports::{
    Attempted, Check, CheckName, CheckedOutPull, ChecksList, ClosedPulls, CommitSha, Compare, Compared, Conclusion,
    Found, HeadName, MainHead, Mergeability, OpenPulls, Progress, PullBody, PullDiff, PullFiles, PullHead, PullList,
    PullNumber, PullState, RecentRuns, Repository, Run, RunList, RunStatus, Unhexed, Unnamed, Unowned, Workflow,
};
use git_ports::{Branch, Unbranched};
use json_ports::JsonFailure;
use machine::{Answered, Asked, Request};
use newtype::{Guarded, Newtype, Wrapping};
use timer_ports::{Elapsed, Wall};

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
const BASE: &str = "89abcdef0123456789abcdef0123456789abcdef";
const NOW: &str = "2026-12-11T00:00:00Z";

#[derive(Debug, thiserror::Error)]
enum Unread {
    #[error(transparent)]
    Owner(#[from] Unowned),
    #[error(transparent)]
    Check(#[from] Unnamed),
    #[error(transparent)]
    Hex(#[from] Unhexed),
    #[error(transparent)]
    Branch(#[from] Unbranched),
    #[error(transparent)]
    Number(#[from] ParseIntError),
    #[error(transparent)]
    Answer(#[from] Unanswered<JsonFailure>),
    #[error("the fixtures name no {0}")]
    Absent(&'static str),
}

#[derive(Debug)]
struct Gh {
    repository: Repository,
    directory: Location,
    now: Wall,
}

impl Gh {
    fn of() -> Result<Gh, Unread> {
        Ok(Gh {
            repository: "Studio-Terza/meta-dev".parse()?,
            directory: Location::from("/w"),
            now: Wall::read(NOW).ok_or(Unread::Absent("hour the requests are made"))?,
        })
    }

    fn heard<Asking: Request>(&self, asking: &Asking, printed: &str) -> Asking::Answer {
        let ran = Ran::Succeeded(Printed::new(printed.to_owned()));
        asking.heard(&[Answered::Ran(Elapsed::default(), vec![Ok(ran)])], self.now)
    }

    fn spoken<Asking: Request>(&self, asking: &Asking) -> Vec<String> {
        asking.asked(self.now).into_iter().flat_map(|asked| self.words(asked)).collect()
    }

    fn words(&self, asked: Asked) -> Vec<String> {
        match asked {
            Asked::Ran(calls) => calls
                .iter()
                .flat_map(|call| {
                    let left = Duration::from(call.deadline(self.now).left(self.now)).as_secs().to_string();
                    let command = call.command();
                    let said = |word: &OsStr| word.to_string_lossy().into_owned();
                    let words: Vec<String> = command.get_args().map(said).collect();
                    [said(command.get_program()), left].into_iter().chain(words)
                })
                .collect(),
            Asked::Paused(..)
            | Asked::Said(..)
            | Asked::Read(..)
            | Asked::ReadFrom(..)
            | Asked::Tailed(..)
            | Asked::Statted(..)
            | Asked::Listed(..)
            | Asked::Made(..)
            | Asked::Wrote(..)
            | Asked::Appended(..)
            | Asked::Fetched(..)
            | Asked::Committed(..)
            | Asked::Locked(..)
            | Asked::Unlocked(..) => Vec::new(),
        }
    }

    fn branch() -> Result<Branch, Unread> {
        Ok("architecture/own-tests".parse()?)
    }

    fn pull() -> Result<PullNumber, Unread> {
        Ok(PullNumber::new("851".parse()?))
    }

    fn sha() -> Result<CommitSha, Unread> {
        Ok(HEAD.parse()?)
    }
}

#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
struct Answer {
    #[serde(rename = "headRefName")]
    branch: Option<HeadName>,
    #[serde(rename = "headRefOid")]
    head: Option<CommitSha>,
    number: Option<PullNumber>,
    state: Option<PullState>,
    mergeable: Option<Mergeability>,
    body: Option<PullBody>,
}

#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
struct Ended {
    #[serde(rename = "workflowName")]
    workflow: Workflow,
    status: Progress,
    conclusion: Conclusion,
}

#[test]
fn a_check_name_is_one_or_more_letters_none_of_them_a_control_character() {
    let named =
        |text: &str| CheckName::try_new(text.to_owned()).map(|read| read.to_string()).map_err(|why| why.to_string());
    let unnamed = Err(String::from("a check name is blank or holds a control character"));
    assert_eq!(named("mutants"), Ok(String::from("mutants")));
    assert_eq!(named("the whole workspace builds"), Ok(String::from("the whole workspace builds")));
    assert_eq!(named(""), unnamed);
    assert_eq!(named("two\nlines"), unnamed);
}

#[test]
fn a_pull_s_diff_is_asked_of_gh_and_read_for_the_base_lines_each_hunk_changes() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking = PullDiff::new(Gh::pull()?, gh.repository.clone(), gh.directory.clone());
        let spoken = ["gh", "60", "pr", "diff", "851", "--repo", "Studio-Terza/meta-dev"];
        assert_eq!(gh.spoken(&asking), spoken.map(String::from));
        let printed = "--- a/crates/one.rs\n+++ b/crates/one.rs\n@@ -12,7 +12,9 @@ fn thing() {\n-was\n+is\n";
        let base = Gh::sha()?;
        let read = gh.heard(&asking, printed).map(|diff| {
            let blames = diff.blames(base, &gh.directory);
            blames.map(|blame| gh.spoken(&blame)).collect::<Vec<Vec<String>>>()
        });
        let blamed = ["git", "60", "blame", "-l", "-s", "-L", "12,+7", HEAD, "--", "crates/one.rs"];
        assert_eq!(read.map_err(|unheard| unheard.to_string()), Ok(vec![blamed.map(String::from).to_vec()]));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_pull_s_head_and_its_files_are_read_from_what_gh_printed() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking = PullHead::<Answer>::new(Gh::pull()?, gh.repository.clone(), gh.directory.clone());
        let printed = format!(r#"{{"headRefName":"architecture/own-tests","headRefOid":"{HEAD}"}}"#);
        let head = gh.heard(&asking, &printed)?;
        let viewing = PullFiles::<Answer>::new(Gh::pull()?, gh.repository.clone(), gh.directory.clone());
        let files = format!(r#"{{"headRefOid":"{HEAD}","body":"spec: architecture#D10","files":[]}}"#);
        let viewed = gh.heard(&viewing, &files)?;
        assert_eq!(head.branch, Some(HeadName::new(String::from("architecture/own-tests"))));
        assert_eq!(head.head, Some(Gh::sha()?));
        assert_eq!(viewed.head, Some(Gh::sha()?));
        assert_eq!(viewed.body, Some(PullBody::new(String::from("spec: architecture#D10"))));
        let fields = |spoken: Vec<String>| spoken.last().cloned();
        assert_eq!(fields(gh.spoken(&asking)), Some(String::from("headRefName,headRefOid")));
        assert_eq!(fields(gh.spoken(&viewing)), Some(String::from("headRefOid,body,files")));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_pull_body_is_its_spec_line_and_the_line_that_says_what_generated_it() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking = CheckedOutPull::<Answer>::new(Gh::branch()?, gh.repository.clone(), gh.directory.clone());
        let printed = format!(r#"{{"number":851,"headRefOid":"{HEAD}","body":"spec: architecture#D10"}}"#);
        let described = gh.heard(&asking, &printed)?;
        let generated = PullBody::generated(&"spec: architecture#D10");
        assert_eq!(described.number, Some(Gh::pull()?));
        assert_eq!(described.head, Some(Gh::sha()?));
        assert_eq!(described.body, Some(PullBody::new(String::from("spec: architecture#D10"))));
        assert_eq!(
            generated.inner(),
            &String::from("spec: architecture#D10\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)")
        );
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn every_pull_gh_listed_is_read_as_the_answer_its_asker_names() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking = PullList::<Answer>::new(gh.repository.clone(), gh.directory.clone());
        let printed = r#"[{"number":851,"state":"OPEN","title":"own tests","headRefName":"architecture/own-tests","body":"spec: architecture#D10\n\nmore"},{"number":850,"state":"MERGED","title":"own crate","headRefName":"architecture/own-crate","body":""}]"#;
        let listed = gh.heard(&asking, printed)?;
        let numbers: Vec<Option<String>> =
            listed.iter().map(|pull| pull.number.map(|number| number.to_string())).collect();
        assert_eq!(numbers, vec![Some(String::from("851")), Some(String::from("850"))]);
        let states: Vec<Option<PullState>> = listed.iter().map(|pull| pull.state).collect();
        assert_eq!(states, vec![Some(PullState::Open), Some(PullState::Merged)]);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn every_open_pull_says_whether_it_merges_cleanly_and_every_closed_one_the_head_it_ended_at() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let opening = OpenPulls::<Answer>::new(gh.repository.clone(), gh.directory.clone());
        let open = format!(
            r#"[{{"number":851,"headRefOid":"{HEAD}","headRefName":"architecture/own-tests","mergeable":"MERGEABLE","body":"spec: architecture#D10"}},{{"number":849,"headRefOid":"{BASE}","headRefName":"architecture/cone","mergeable":"CONFLICTING"}}]"#
        );
        let opened = gh.heard(&opening, &open)?;
        let closing = ClosedPulls::<Answer>::new(gh.repository.clone(), gh.directory.clone());
        let closed = format!(
            r#"[{{"number":850,"headRefName":"architecture/own-crate","headRefOid":"{HEAD}","mergedAt":"{NOW}"}},{{"number":848,"headRefName":"architecture/deep","headRefOid":"{BASE}","mergedAt":null}}]"#
        );
        let shut = gh.heard(&closing, &closed)?;
        let merging: Vec<Option<Mergeability>> = opened.iter().map(|pull| pull.mergeable).collect();
        assert_eq!(merging, vec![Some(Mergeability::Clean), Some(Mergeability::Conflicting)]);
        let heads: Vec<Option<CommitSha>> = shut.iter().map(|pull| pull.head).collect();
        assert_eq!(heads, vec![Some(Gh::sha()?), Some(BASE.parse()?)]);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_run_gh_listed_says_its_workflow_attempt_and_whether_it_is_active_passed_failed_or_cancelled() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking = RecentRuns::<Ended>::new(gh.repository.clone(), gh.directory.clone());
        let run = |id: u32, workflow: &str, attempt: u32, status: &str, conclusion: &str| {
            format!(
                r#"{{"databaseId":{id},"headBranch":"architecture/own-tests","headSha":"{HEAD}","workflowName":"{workflow}","attempt":{attempt},"status":"{status}","conclusion":"{conclusion}","updatedAt":"{NOW}"}}"#
            )
        };
        let printed = format!(
            "[{},{},{},{}]",
            run(1, "ci", 3, "completed", "success"),
            run(2, "mutants", 1, "in_progress", ""),
            run(3, "kill-matrix", 1, "completed", "cancelled"),
            run(4, "ci", 1, "completed", "timed_out"),
        );
        let runs = gh.heard(&asking, &printed)?;
        let read: Vec<(Workflow, RunStatus)> =
            runs.iter().map(|ended| (ended.workflow, RunStatus::concluded(ended.status, ended.conclusion))).collect();
        assert_eq!(
            read,
            vec![
                (Workflow::Ci, RunStatus::Passed),
                (Workflow::Mutants, RunStatus::Active),
                (Workflow::Other, RunStatus::Cancelled),
                (Workflow::Ci, RunStatus::Failed),
            ]
        );
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_comparison_is_behind_only_when_it_holds_a_commit_and_it_joins_what_each_message_cites() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking =
            Compare::Behind { head: Gh::sha()?, repository: gh.repository.clone(), directory: gh.directory.clone() };
        let behind = r#"{"commits":[{"commit":{"message":"one\n\nSpec: a#D1, b#D2"}},{"commit":{"message":"two\n\nSpec: b#D2 (part)"}}]}"#;
        let level = r#"{"commits":[]}"#;
        let compared = gh.heard(&asking, behind)?;
        let same = gh.heard(&asking, level)?;
        let cited = |held: Compared| held.cites().to_string();
        assert_eq!(compared.behind().map(cited), Some(String::from("spec: a#D1, b#D2 (part)")));
        assert_eq!(same.behind().map(cited), None);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn the_head_of_main_is_the_oid_the_graph_named_or_nothing() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking = MainHead::new(gh.repository.clone(), gh.directory.clone());
        let found = format!(r#"{{"data":{{"repository":{{"ref":{{"target":{{"oid":"{HEAD}"}}}}}}}}}}"#);
        let absent = r#"{"data":{"repository":{"ref":null}}}"#;
        let head: Found = gh.heard(&asking, &found)?;
        let none: Found = gh.heard(&asking, absent)?;
        assert_eq!(head.head().map(|sha| sha.to_string()), Some(String::from(HEAD)));
        assert_eq!(none.head(), None);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_check_passes_under_its_own_name_when_it_is_green_or_was_skipped() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking = ChecksList::new(Gh::pull()?, gh.repository.clone(), gh.directory.clone());
        let printed = r#"[{"name":"ci","bucket":"pass"},{"name":"mutants","bucket":"fail"},{"name":"lint","bucket":"pending"},{"name":"fuzz","bucket":"skipping"},{"name":"seed","bucket":"cancel"}]"#;
        let checks: Vec<Check> = gh.heard(&asking, printed)?;
        let named = ["ci", "mutants", "lint", "fuzz", "seed", "absent"];
        let every =
            named.into_iter().map(|name| CheckName::try_new(name.to_owned())).collect::<Result<Vec<_>, Unnamed>>()?;
        let passed: Vec<String> = every
            .iter()
            .filter(|name| checks.iter().any(|check| check.passed(name).is_some()))
            .map(ToString::to_string)
            .collect();
        assert_eq!(passed, vec![String::from("ci"), String::from("fuzz")]);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_run_s_earlier_attempts_are_asked_for_one_by_one_and_the_gate_they_failed_is_named() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking = RunList::new(Gh::sha()?, gh.repository.clone(), gh.directory.clone());
        let runs: Vec<Run> = gh.heard(&asking, r#"[{"databaseId":4242,"attempt":3},{"databaseId":99,"attempt":1}]"#)?;
        let earlier: Vec<Vec<String>> = runs
            .iter()
            .flat_map(|run| run.earlier(&gh.repository, &gh.directory))
            .map(|attempt| gh.spoken(&attempt))
            .collect();
        let attempted = r#"{"jobs":[{"name":"ci","conclusion":"success"},{"name":"mutants","conclusion":"failure"},{"name":"lint","conclusion":"skipped"}]}"#;
        let clean = r#"{"jobs":[{"name":"ci","conclusion":"success"},{"name":"lint","conclusion":"neutral"}]}"#;
        let gated = |printed: &str| -> Result<Option<String>, Unread> {
            let run = runs.first().ok_or(Unread::Absent("run to view"))?;
            let attempt = run.earlier(&gh.repository, &gh.directory).next().ok_or(Unread::Absent("earlier attempt"))?;
            let read: Attempted = gh.heard(&attempt, printed)?;
            Ok(read.gated().map(|name| name.to_string()))
        };
        assert_eq!(earlier.len(), 2);
        assert_eq!(
            earlier.first().cloned(),
            Some(vec![
                String::from("gh"),
                String::from("60"),
                String::from("run"),
                String::from("view"),
                String::from("4242"),
                String::from("--repo"),
                String::from("Studio-Terza/meta-dev"),
                String::from("--attempt"),
                String::from("1"),
                String::from("--json"),
                String::from("jobs"),
            ])
        );
        assert_eq!(gated(attempted)?, Some(String::from("mutants")));
        assert_eq!(gated(clean)?, None);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}
