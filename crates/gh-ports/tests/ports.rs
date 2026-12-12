use std::num::ParseIntError;

use dispatch_ports::{Printed, Ran, Unanswered};
use file_ports::Location;
use gh_ports::{
    Attempted, BranchPull, Check, CheckName, CheckedOutPull, ChecksList, ChecksWatch, Closed, ClosedPulls, CommitSha,
    Compare, Compared, Described, Found, Head, Listed, Mergeability, Open, OpenPulls, Opened, PullBody, PullDiff,
    PullFiles, PullHead, PullList, PullNumber, PullState, RecentRuns, RemoteHead, Repository, Run, RunList, RunStatus,
    State, Unhexed, Unowned, Viewed, Workflow, Workflowed,
};
use git_ports::{Branch, Unbranched};
use json_ports::JsonFailure;
use machine::{Answered, Asked, Request};
use newtype::Wrapping;
use timer_ports::{Elapsed, Wall};

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
const BASE: &str = "89abcdef0123456789abcdef0123456789abcdef";
const NOW: &str = "2026-12-11T00:00:00Z";
const LINK: &str = "https://github.com/Studio-Terza/meta-dev/actions/runs/4242/job/8484";

#[derive(Debug, thiserror::Error)]
enum Unread {
    #[error(transparent)]
    Owner(#[from] Unowned),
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
        asking.heard(&Answered::Ran(Elapsed::default(), vec![Ok(ran)]), self.now)
    }

    fn spoken<Asking: Request>(&self, asking: &Asking) -> Vec<String> {
        match asking.asked(self.now) {
            Asked::Ran(calls) => calls
                .iter()
                .flat_map(|call| {
                    let timeout = call.timeout().inner().to_string();
                    [call.program().to_owned(), timeout].into_iter().chain(call.arguments().iter().cloned())
                })
                .collect(),
            Asked::Paused(..)
            | Asked::Said(..)
            | Asked::Read(..)
            | Asked::ReadFrom(..)
            | Asked::Tailed(..)
            | Asked::Statted(..)
            | Asked::Resolved(..)
            | Asked::Listed(..)
            | Asked::Made(..)
            | Asked::Wrote(..)
            | Asked::Appended(..)
            | Asked::Fetched(..)
            | Asked::Committed(..)
            | Asked::Locked(..)
            | Asked::Unlocked(..)
            | Asked::All(..) => Vec::new(),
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

#[test]
fn a_repository_is_an_owner_and_a_name_however_it_is_read_and_it_shows_both() {
    let checked = || -> Result<(), Unread> {
        let read = Repository::remote("git@github.com:Studio-Terza/meta-dev.git");
        let named = |repository: &Repository| format!("{}/{}", repository.owner(), repository.name());
        let spelled =
            |text: &str| text.parse::<Repository>().map(|owned| owned.to_string()).map_err(|why| why.to_string());
        let unowned = Err(String::from(
            "a repository is an owner of letters, digits, '-' or '_', a '/', and a name that may hold '.' too",
        ));
        assert_eq!(read.as_ref().map(named), Some(String::from("Studio-Terza/meta-dev")));
        assert_eq!(spelled("Studio-Terza/meta-dev"), Ok(String::from("Studio-Terza/meta-dev")));
        assert_eq!(
            Repository::try_from(String::from("o/n.rs")).map_err(|why| why.to_string()),
            Ok(Repository::remote("https://github.com/o/n.rs").ok_or(Unread::Absent("slug of a remote url"))?)
        );
        assert_eq!(spelled("no-slash"), unowned);
        assert_eq!(Repository::remote("git@example.com:o/n.git"), None);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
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
        let asking = PullDiff { pull: Gh::pull()?, repository: gh.repository.clone(), directory: gh.directory.clone() };
        let spoken = ["gh", "60", "pr", "diff", "851", "--repo", "Studio-Terza/meta-dev"];
        assert_eq!(gh.spoken(&asking), spoken.map(String::from));
        let printed = "--- a/crates/one.rs\n+++ b/crates/one.rs\n@@ -12,7 +12,9 @@ fn thing() {\n-was\n+is\n";
        let read = gh.heard(&asking, printed).map(|diff| {
            let hunks = diff.hunks();
            hunks.read().iter().map(|hunk| format!("{} {}", hunk.path(), hunk.range())).collect()
        });
        assert_eq!(read.map_err(|unheard| unheard.to_string()), Ok(vec![String::from("crates/one.rs 12,+7")]));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_pull_s_head_and_its_files_are_read_from_what_gh_printed() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking = PullHead { pull: Gh::pull()?, repository: gh.repository.clone(), directory: gh.directory.clone() };
        let printed = format!(r#"{{"headRefName":"architecture/own-tests","headRefOid":"{HEAD}"}}"#);
        let head: Head = gh.heard(&asking, &printed)?;
        let viewing =
            PullFiles { pull: Gh::pull()?, repository: gh.repository.clone(), directory: gh.directory.clone() };
        let files = format!(
            r#"{{"headRefOid":"{HEAD}","body":"spec: architecture#D10","files":[{{"path":"crates/ci/src/mutants.rs","additions":10,"deletions":3}},{{"path":"ci/limits.toml","additions":1,"deletions":0}}]}}"#
        );
        let viewed: Viewed = gh.heard(&viewing, &files)?;
        assert_eq!(head.branch().to_string(), String::from("architecture/own-tests"));
        assert_eq!(head.head().to_string(), String::from(HEAD));
        assert_eq!(viewed.head().to_string(), String::from(HEAD));
        assert_eq!(viewed.body().inner(), &String::from("spec: architecture#D10"));
        assert_eq!(viewed.net(|path| path.contains("crates/")), 7);
        assert_eq!(viewed.net(|_every| true), 8);
        assert_eq!(viewed.net(|_none| false), 0);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_pull_body_is_its_spec_line_and_the_line_that_says_what_generated_it() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking = CheckedOutPull {
            branch: Gh::branch()?,
            repository: gh.repository.clone(),
            directory: gh.directory.clone(),
        };
        let printed = format!(r#"{{"number":851,"headRefOid":"{HEAD}","body":"spec: architecture#D10"}}"#);
        let described: Described = gh.heard(&asking, &printed)?;
        let generated = PullBody::generated(&"spec: architecture#D10");
        assert_eq!(described.number().to_string(), String::from("851"));
        assert_eq!(described.head().to_string(), String::from(HEAD));
        assert_eq!(described.body().inner(), &String::from("spec: architecture#D10"));
        assert_eq!(
            generated.inner(),
            &String::from("spec: architecture#D10\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)")
        );
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn every_pull_gh_listed_says_its_number_state_title_branch_and_first_body_line() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking = PullList { repository: gh.repository.clone(), directory: gh.directory.clone() };
        let printed = r#"[{"number":851,"state":"OPEN","title":"own tests","headRefName":"architecture/own-tests","body":"spec: architecture#D10\n\nmore"},{"number":850,"state":"MERGED","title":"own crate","headRefName":"architecture/own-crate","body":""}]"#;
        let listed: Vec<Listed> = gh.heard(&asking, printed)?;
        let shown = |pull: &Listed| {
            format!(
                "{} {:?} {} {} {:?}",
                pull.number(),
                pull.state(),
                pull.title(),
                pull.headed().as_ref(),
                pull.summary()
            )
        };
        assert_eq!(
            listed.iter().map(shown).collect::<Vec<String>>(),
            vec![
                String::from("851 Open own tests architecture/own-tests Some(\"spec: architecture#D10\")"),
                String::from("850 Merged own crate architecture/own-crate None"),
            ]
        );
        assert_eq!(
            listed.iter().map(Listed::state).collect::<Vec<PullState>>(),
            vec![PullState::Open, PullState::Merged]
        );
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn every_open_pull_says_whether_it_merges_cleanly_and_every_closed_one_when_it_merged() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let opening = OpenPulls { repository: gh.repository.clone(), directory: gh.directory.clone() };
        let open = format!(
            r#"[{{"number":851,"headRefOid":"{HEAD}","headRefName":"architecture/own-tests","mergeable":"MERGEABLE","body":"spec: architecture#D10"}},{{"number":849,"headRefOid":"{BASE}","headRefName":"architecture/cone","mergeable":"CONFLICTING"}}]"#
        );
        let opened: Vec<Open> = gh.heard(&opening, &open)?;
        let closing = ClosedPulls { repository: gh.repository.clone(), directory: gh.directory.clone() };
        let closed = format!(
            r#"[{{"number":850,"headRefName":"architecture/own-crate","headRefOid":"{HEAD}","mergedAt":"{NOW}"}},{{"number":848,"headRefName":"architecture/deep","headRefOid":"{BASE}","mergedAt":null}}]"#
        );
        let shut: Vec<Closed> = gh.heard(&closing, &closed)?;
        let shown = |pull: &Open| {
            format!("{} {} {} {:?} {:?}", pull.number(), pull.head(), pull.branch(), pull.mergeable(), pull.summary())
        };
        let ended = |pull: &Closed| {
            format!("{} {} {} {:?}", pull.number(), pull.branch().as_ref(), pull.head(), pull.merged().is_some())
        };
        assert_eq!(
            opened.iter().map(shown).collect::<Vec<String>>(),
            vec![
                format!("851 {HEAD} architecture/own-tests Clean Some(\"spec: architecture#D10\")"),
                format!("849 {BASE} architecture/cone Conflicting None"),
            ]
        );
        assert_eq!(opened.first().map(Open::mergeable), Some(Mergeability::Clean));
        assert_eq!(
            shut.iter().map(ended).collect::<Vec<String>>(),
            vec![format!("850 architecture/own-crate {HEAD} true"), format!("848 architecture/deep {BASE} false")]
        );
        assert_eq!(shut.first().and_then(Closed::merged), Some(gh.now));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_run_gh_listed_says_its_workflow_attempt_and_whether_it_is_active_passed_failed_or_cancelled() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking = RecentRuns { repository: gh.repository.clone(), directory: gh.directory.clone() };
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
        let runs: Vec<Workflowed> = gh.heard(&asking, &printed)?;
        let shown = |held: &Workflowed| {
            format!(
                "{} {} {} {} {} {:?}",
                held.id(),
                held.branch().as_ref(),
                held.head(),
                held.workflow(),
                held.attempt(),
                held.status()
            )
        };
        assert_eq!(
            runs.iter().map(shown).collect::<Vec<String>>(),
            vec![
                format!("1 architecture/own-tests {HEAD} ci 3 Passed"),
                format!("2 architecture/own-tests {HEAD} mutants 1 Active"),
                format!("3 architecture/own-tests {HEAD} other 1 Cancelled"),
                format!("4 architecture/own-tests {HEAD} ci 1 Failed"),
            ]
        );
        assert_eq!(runs.first().map(Workflowed::workflow), Some(Workflow::Ci));
        assert_eq!(runs.first().map(Workflowed::updated), Some(gh.now));
        assert_eq!(runs.first().map(Workflowed::status), Some(RunStatus::Passed));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_comparison_is_behind_only_when_it_holds_a_commit_and_it_says_each_message() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking =
            Compare::Behind { head: Gh::sha()?, repository: gh.repository.clone(), directory: gh.directory.clone() };
        let behind =
            r#"{"commits":[{"commit":{"message":"a first commit"}},{"commit":{"message":"a second commit"}}]}"#;
        let level = r#"{"commits":[]}"#;
        let compared = gh.heard(&asking, behind)?;
        let same = gh.heard(&asking, level)?;
        let messages = |held: Compared| {
            held.messages().iter().map(|message| AsRef::<str>::as_ref(message).to_owned()).collect::<Vec<String>>()
        };
        assert_eq!(
            compared.behind().map(messages),
            Some(vec![String::from("a first commit"), String::from("a second commit")])
        );
        assert_eq!(same.behind().map(messages), None);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn the_head_of_a_remote_branch_is_the_oid_the_graph_named_or_nothing() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking =
            RemoteHead { branch: Gh::branch()?, repository: gh.repository.clone(), directory: gh.directory.clone() };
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
fn every_check_says_whether_it_passed_failed_or_is_still_waiting_and_which_job_logged_it() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking =
            ChecksList { pull: Gh::pull()?, repository: gh.repository.clone(), directory: gh.directory.clone() };
        let printed = format!(
            r#"[{{"name":"ci","bucket":"pass","link":"{LINK}"}},{{"name":"mutants","bucket":"fail","link":""}},{{"name":"lint","bucket":"pending","link":""}},{{"name":"fuzz","bucket":"skipping","link":""}},{{"name":"seed","bucket":"cancel","link":""}}]"#
        );
        let checks: Vec<Check> = gh.heard(&asking, &printed)?;
        let shown = |check: &Check| {
            format!("{} {:?} {:?}", check.name(), check.state(), check.job().map(|job| job.to_string()))
        };
        assert_eq!(
            checks.iter().map(shown).collect::<Vec<String>>(),
            vec![
                String::from("ci Passed Some(\"8484\")"),
                String::from("mutants Failed None"),
                String::from("lint Waiting None"),
                String::from("fuzz Passed None"),
                String::from("seed Failed None"),
            ]
        );
        assert_eq!(checks.first().map(Check::state), Some(State::Passed));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_run_s_earlier_attempts_are_asked_for_one_by_one_and_the_gate_they_failed_is_named() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let asking = RunList { commit: Gh::sha()?, repository: gh.repository.clone(), directory: gh.directory.clone() };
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

#[test]
fn a_pull_s_checks_are_watched_for_twenty_minutes_and_an_opened_pull_answers_with_its_number() {
    let checked = || -> Result<(), Unread> {
        let gh = Gh::of()?;
        let watching =
            ChecksWatch { pull: Gh::pull()?, repository: gh.repository.clone(), directory: gh.directory.clone() };
        let branching =
            BranchPull { branch: Gh::branch()?, repository: gh.repository.clone(), directory: gh.directory.clone() };
        let opened: Opened = gh.heard(&branching, r#"{"number":851}"#)?;
        assert_eq!(
            gh.spoken(&watching),
            vec![
                String::from("gh"),
                String::from("1200"),
                String::from("pr"),
                String::from("checks"),
                String::from("851"),
                String::from("--repo"),
                String::from("Studio-Terza/meta-dev"),
                String::from("--watch"),
                String::from("--fail-fast"),
            ]
        );
        assert_eq!(opened.pull().to_string(), String::from("851"));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}
