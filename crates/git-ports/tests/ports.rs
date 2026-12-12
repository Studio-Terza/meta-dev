use dispatch_ports::{Printed, Ran};
use file_ports::Location;
use git_ports::{Blame, Branch, Changes, CommitSha, Listing, Log, Remote, Unbranched, Unhexed};
use grammar::Grammar;
use grammar::git::{Hunks, Worktree};
use grammar::report::BranchName;
use machine::{Answered, Asked, Request};
use timer_ports::{Elapsed, Wall};

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER: &str = "89abcdef0123456789abcdef0123456789abcdef";
const BASE: &str = OTHER;
const URL: &str = "git@github.com:Studio-Terza/meta-dev.git";
const NOW: &str = "2026-12-12T00:00:00Z";

#[test]
fn a_remote_is_the_url_git_printed_for_it() {
    assert_eq!(Remote::read(URL).as_ref().map(Remote::url), Some(URL));
    assert_eq!(Remote::read("").as_ref().map(Remote::url), Some(""));
}

#[test]
fn a_worktree_listing_names_each_checkout_with_the_head_and_branch_it_is_on() {
    let listed = format!(
        "worktree /scraps/wt-tests\nHEAD {HEAD}\nbranch refs/heads/architecture/own-tests\n\nworktree /scraps/wt-spill\nHEAD {OTHER}\ndetached\n"
    );
    let shown = |worktree: &Worktree<'_>| {
        let branch = worktree.branch().map(|branch| branch.to_string());
        format!("{} {:?} {branch:?}", worktree.path(), worktree.head())
    };
    let read = Listing::read(&listed);
    let trees = read.as_ref().map(|listing| listing.worktrees().listed().iter().map(shown).collect::<Vec<String>>());
    assert_eq!(
        trees,
        Some(vec![
            format!("/scraps/wt-tests Some({HEAD:?}) Some(\"architecture/own-tests\")"),
            format!("/scraps/wt-spill Some({OTHER:?}) None"),
        ])
    );
    assert_eq!(Listing::read("").map(|listing| listing.worktrees().listed().len()), Some(0));
}

#[test]
fn a_status_is_dirty_when_git_printed_a_line_and_clean_when_it_printed_none() {
    let lines = |printed: &str| Changes::read(printed).map(|changes| changes.lines().to_vec());
    assert_eq!(
        lines(" M crates/ci/src/mutants.rs\n?? crates/ci/tests/cases.toml\n"),
        Some(vec![String::from(" M crates/ci/src/mutants.rs"), String::from("?? crates/ci/tests/cases.toml")])
    );
    assert_eq!(lines(""), Some(Vec::new()));
    let dirty = |printed: &str| Changes::read(printed).and_then(Changes::dirty).map(|changes| changes.lines().len());
    assert_eq!(dirty(" M a\n"), Some(1));
    assert_eq!(dirty(""), None);
}

#[test]
fn a_branch_is_an_area_and_a_topic_however_it_is_read_and_it_shows_what_it_read() {
    let spelled = |branch: Result<Branch, Unbranched>| {
        branch.map(|read| read.to_string()).map_err(|unbranched| unbranched.to_string())
    };
    let topic = || Ok(String::from("architecture/own-tests"));
    let unbranched = || Err(String::from("not a branch name of the form area/topic"));
    let named = BranchName::read("architecture/own-tests").map(Branch::from);
    assert_eq!(named.as_ref().map(Branch::to_string), Some(String::from("architecture/own-tests")));
    assert_eq!(Branch::read("architecture/own-tests\n"), named);
    assert_eq!(spelled("architecture/own-tests".parse::<Branch>()), topic());
    assert_eq!(spelled(Branch::try_from(String::from("architecture/own-tests"))), topic());
    assert_eq!(spelled(Branch::parsed("architecture/own-tests\nanother/branch\n")), topic());
    assert_eq!(spelled(Branch::parsed("main")), unbranched());
    assert_eq!(spelled(Branch::parsed("")), unbranched());
    assert_eq!(spelled("a branch with spaces".parse::<Branch>()), unbranched());
    assert_eq!(Branch::read("main"), None);
}

#[derive(Debug, thiserror::Error)]
enum Unread {
    #[error(transparent)]
    Hex(#[from] Unhexed),
    #[error("the fixtures name no {0}")]
    Absent(&'static str),
}

#[derive(Debug)]
struct Git {
    now: Wall,
}

impl Git {
    fn of() -> Result<Git, Unread> {
        Ok(Git { now: Wall::read(NOW).ok_or(Unread::Absent("hour the requests are made"))? })
    }

    fn heard<Asking: Request>(&self, asking: &Asking, printed: &str) -> Asking::Answer {
        let ran = Ran::Succeeded(Printed::new(printed.to_owned()));
        asking.heard(&Answered::Ran(Elapsed::default(), vec![Ok(ran)]), self.now)
    }

    fn spoken<Asking: Request>(&self, asking: &Asking) -> Vec<String> {
        match asking.asked(self.now) {
            Asked::Ran(calls) => calls
                .iter()
                .flat_map(|call| [call.program().to_owned()].into_iter().chain(call.arguments().iter().cloned()))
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
            | Asked::Unlocked(..)
            | Asked::All(..) => Vec::new(),
        }
    }
}

#[test]
fn a_commit_sha_is_forty_hexadecimal_digits_and_shows_them_back() {
    let read = |text: &str| text.parse::<CommitSha>().map(|sha| sha.to_string()).map_err(|why| why.to_string());
    let unhexed = Err(String::from("not a full commit sha of forty hexadecimal digits"));
    assert_eq!(read(HEAD), Ok(String::from(HEAD)));
    assert_eq!(read(BASE), Ok(String::from(BASE)));
    assert_eq!(read("0123456789abcdef"), unhexed);
    assert_eq!(read("the head of the branch"), unhexed);
}

#[test]
fn a_blame_asks_for_one_hunk_s_range_at_one_base_and_hears_the_commit_of_each_line() {
    let checked = || -> Result<(), Unread> {
        let git = Git::of()?;
        let hunks = Hunks::from("--- a/crates/one.rs\n@@ -12,3 +12,4 @@\n");
        let hunk = hunks.read().first().ok_or(Unread::Absent("hunk"))?;
        let blame = Blame {
            range: hunk.range(),
            base: BASE.parse()?,
            path: Location::from(hunk.path()),
            directory: Location::from("/w"),
        };
        let spoken = ["git", "blame", "-l", "-s", "-L", "12,+3", BASE, "--", "crates/one.rs"];
        assert_eq!(git.spoken(&blame), spoken.map(String::from));
        let printed = format!("{HEAD} 12) fn thing() {{\n^{BASE} 13)     ran();\n{HEAD} 14) }}\n");
        let blamed = git.heard(&blame, &printed).map(|heard| heard.blames().read().join(" "));
        assert_eq!(blamed.map_err(|unheard| unheard.to_string()), Ok(format!("{HEAD} {BASE} {HEAD}")));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_log_asks_for_one_commit_s_message_and_hears_it_whole() {
    let checked = || -> Result<(), Unread> {
        let git = Git::of()?;
        let log = Log { commit: HEAD.parse()?, directory: Location::from("/w") };
        assert_eq!(git.spoken(&log), ["git", "log", "--no-walk", "--format=%B", HEAD].map(String::from));
        let printed = "Read the blame\n\nSpec: architecture#D7 (part)\n";
        let heard = git.heard(&log, printed).map(|logged| logged.as_ref().to_owned());
        assert_eq!(heard.map_err(|unheard| unheard.to_string()), Ok(String::from(printed)));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}
