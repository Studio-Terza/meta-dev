use dispatch_ports::{Complained, DispatchFailure, Printed, Ran};
use file_ports::Location;
use git_ports::{Homed, Repository, Worktree, WorktreeList};
use grammar::Spelt;
use machine::Called;
use newtype::Newtype;
use timer_ports::Wall;

const NOW: &str = "2026-12-12T00:00:00Z";
const CHECKOUT: &str = "/w/main";
const LISTED: &str = r#"{"path":"/w/main","branch":"main","upstream":""}
{"path":"/w/wt-merged","branch":"area/merged","upstream":"[gone]"}
{"path":"/w/wt-ahead","branch":"area/ahead","upstream":"[ahead 1, behind 2]"}
"#;

#[test]
fn a_search_for_home_directories_tells_each_line_git_printed_once_and_never_reads_a_failure_as_none_found() {
    let told = |ran: Ran| Homed::found(Ok(ran)).iter().map(ToString::to_string).collect::<Vec<String>>();
    let failed = |said: &str| told(Ran::Failed(Printed::default(), Complained::new(said.to_owned())));
    let named =
        |line: &str| format!("{line} is under a home directory; what git tracks is published, so name another root");
    let unsearched = |why: &str| [format!("cannot search what git tracks for home directories: {why}")];
    let printed = Printed::new("a.json:1:/h/\na.json:1:/h/\nb.txt:3:/h/\n".to_owned());
    assert_eq!(told(Ran::Succeeded(printed)), [named("a.json:1:/h/"), named("b.txt:3:/h/")]);
    assert_eq!(failed(""), Vec::<String>::new());
    assert_eq!(failed("fatal: not a git repository\n"), unsearched("fatal: not a git repository"));
    assert_eq!(told(Ran::Overdue), unsearched("git did not finish"));
    let unjoined = Homed::found(Err(DispatchFailure::Unjoined));
    assert_eq!(
        unjoined.iter().map(ToString::to_string).collect::<Vec<String>>(),
        unsearched(&DispatchFailure::Unjoined.to_string())
    );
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
    fn heard<Asking: Called>(_asking: &Asking, printed: &str) -> Option<Asking::Answer> {
        let now = Wall::spelled(NOW)?;
        Some(Asking::read(Ok(Ran::Succeeded(Printed::new(printed.to_owned()))), now, now))
    }

    fn worktrees() -> Vec<Worktree> {
        let listed = Git::heard(&WorktreeList::new(Location::from(CHECKOUT)), LISTED);
        listed.into_iter().flatten().flatten().collect()
    }
}

#[test]
fn a_worktree_is_a_branch_checked_out_somewhere_beside_the_main_checkout() {
    let beside = Git::worktrees().into_iter().filter_map(|worktree| worktree.beside(&Location::from(CHECKOUT)));
    assert_eq!(
        beside.map(|worktree| worktree.to_string()).collect::<Vec<String>>(),
        ["/w/wt-merged on area/merged", "/w/wt-ahead on area/ahead"]
    );
    let unread = Git::heard(&WorktreeList::new(Location::from(CHECKOUT)), "not json");
    assert!(unread.is_some_and(|listed| listed.is_err()));
}

#[test]
fn a_branch_is_gone_only_when_git_says_its_upstream_is() {
    let gone = Git::worktrees().into_iter().filter_map(Worktree::gone);
    assert_eq!(gone.map(|worktree| worktree.to_string()).collect::<Vec<String>>(), ["/w/wt-merged on area/merged"]);
}
