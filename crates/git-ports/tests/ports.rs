use std::process::ExitCode;

use dispatch_ports::{Complained, Printed, Ran, Unanswered};
use file_ports::Location;
use git_ports::{Homed, Repository, Worktree, WorktreeList};
use grammar::Spelt;
use machine::{Called, Refusal};
use newtype::Newtype;
use test_failure::{Failed, Passed};

const CHECKOUT: &str = "/w/main";
const LISTED: &str = r#"{"path":"/w/main","branch":"main","upstream":""}
{"path":"/w/wt-merged","branch":"area/merged","upstream":"[gone]"}
{"path":"/w/wt-ahead","branch":"area/ahead","upstream":"[ahead 1, behind 2]"}
"#;

#[test]
fn a_search_for_home_directories_tells_each_line_git_printed_once_and_never_reads_a_failure_as_none_found()
-> Result<ExitCode, Failed> {
    let told = |ran: Ran| -> Result<Vec<String>, Unanswered> {
        Ok(Homed::found(ran)?.iter().map(ToString::to_string).collect())
    };
    let failed = |said: &str| told(Ran::Failed(Printed::default(), Complained::new(said.to_owned())));
    let why = |tried: Result<Vec<String>, Unanswered>| tried.map_err(|unanswered| unanswered.to_string());
    let named =
        |line: &str| format!("{line} is under a home directory; what git tracks is published, so name another root");
    let printed = Printed::new("a.json:1:/h/\na.json:1:/h/\nb.txt:3:/h/\n".to_owned());
    let broken = "fatal: not a git repository\n";
    Passed::all([
        Passed::equal(&told(Ran::Succeeded(printed))?, &vec![named("a.json:1:/h/"), named("b.txt:3:/h/")]),
        Passed::equal(&failed("")?, &Vec::new()),
        Passed::equal(
            &why(failed(broken)),
            &Err(Unanswered::Failed(Complained::new(broken.to_owned())).to_string()),
        ),
        Passed::equal(&why(told(Ran::Overdue)), &Err(Unanswered::Overdue.to_string())),
    ])
}

#[test]
fn a_repository_is_read_from_the_github_url_git_printed_for_a_remote() {
    let read = |url: &str| Repository::spelled(url).map(|held| held.to_string());
    let named = |name: &str| Some(String::from(name));
    assert_eq!(read("https://github.com/Studio-Terza/basho.git\n"), named("Studio-Terza/basho"));
    assert_eq!(read("https://github.com/Studio-Terza/basho"), named("Studio-Terza/basho"));
    assert_eq!(read("git@github.com:owner/name.github.io.git\n"), named("owner/name.github.io"));
    assert_eq!(read("https://gitlab.com/Studio-Terza/basho.git"), None);
    assert_eq!(read("https://github.com/Studio-Terza/basho.git/extra"), None);
    assert_eq!(read("https://github.com/Studio-Terza\n"), None);
    assert_eq!(read(""), None);
}

#[derive(Debug)]
struct Git;

impl Git {
    fn listed(printed: &str) -> Result<Vec<Worktree>, Refusal> {
        WorktreeList::read(Ran::Succeeded(Printed::new(printed.to_owned())))
    }

    fn shown(worktrees: impl Iterator<Item = Worktree>) -> Vec<String> {
        worktrees.map(|worktree| worktree.to_string()).collect()
    }
}

#[test]
fn a_worktree_is_a_branch_checked_out_somewhere_beside_the_main_checkout() -> Result<ExitCode, Failed> {
    let main = Location::from(CHECKOUT);
    let beside = Git::listed(LISTED)?.into_iter().filter_map(|worktree| worktree.beside(&main));
    let unread = Git::listed("not json").map_err(|unread| unread.to_string());
    Passed::all([
        Passed::equal(
            &Git::shown(beside),
            &["/w/wt-merged on area/merged", "/w/wt-ahead on area/ahead"].map(str::to_owned).to_vec(),
        ),
        Passed::equal(&unread, &Err("expected ident at line 1 column 2".to_owned())),
    ])
}

#[test]
fn a_branch_is_gone_only_when_git_says_its_upstream_is() -> Result<ExitCode, Failed> {
    let gone = Git::listed(LISTED)?.into_iter().filter_map(Worktree::gone);
    Passed::equal(&Git::shown(gone), &vec!["/w/wt-merged on area/merged".to_owned()])
}
