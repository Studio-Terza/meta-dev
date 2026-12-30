use dispatch_ports::{Complained, DispatchFailure, Printed, Ran};
use file_ports::Location;
use git_ports::{Fetch, Homed, Repository, Worktree, WorktreeList};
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

#[test]
fn a_repository_is_spelled_as_its_owner_a_slash_and_its_name() {
    let spelled = |text: &str| text.parse::<Repository>().map(|held| held.to_string()).map_err(|why| why.to_string());
    let unowned = || {
        Err(String::from(
            "a repository is an owner of letters, digits, '-' or '_', a '/', and a name that may hold '.' too",
        ))
    };
    assert_eq!(spelled("Studio-Terza/basho"), Ok(String::from("Studio-Terza/basho")));
    assert_eq!(spelled("owner/name.github.io"), Ok(String::from("owner/name.github.io")));
    assert_eq!(spelled("o/n.rs"), spelled("https://github.com/o/n.rs"));
    assert_eq!(["no-slash", "o/r/extra", "o.x/r", "/r", "o/", "", "o/r\n"].map(spelled), [(); 7].map(|()| unowned()));
}

#[derive(Debug)]
struct Git;

impl Git {
    fn heard<Asking: Called>(_asking: &Asking, printed: &str) -> Option<Asking::Answer> {
        let now = Wall::spelled(NOW)?;
        Some(Asking::read(Ok(Ran::Succeeded(Printed::new(printed.to_owned()))), now, now))
    }

    fn spoken(asking: &impl Called) -> String {
        let command = asking.call().command();
        let words = [command.get_program()].into_iter().chain(command.get_args());
        words.map(|word| word.to_string_lossy().into_owned()).collect::<Vec<String>>().join(" ")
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

#[test]
fn a_worktree_s_day_is_quiet_when_the_search_of_its_files_and_its_branch_s_log_finds_nothing() {
    let checkout = Location::from(CHECKOUT);
    let days: Vec<_> = Git::worktrees().iter().skip(1).take(1).map(|worktree| worktree.day(&checkout)).collect();
    assert_eq!(
        days.iter().map(Git::spoken).collect::<Vec<String>>(),
        ["find /w/wt-merged /w/main/.git/logs/refs/heads/area/merged -mmin -1440 -print -quit"]
    );
    let heard = |printed: &str| -> Vec<Result<String, String>> {
        let read = days.iter().filter_map(|day| Git::heard(day, printed));
        read.map(|day| day.map(|quiet| format!("{quiet:?}")).map_err(|why| why.to_string())).collect()
    };
    assert_eq!(heard(""), [Ok(String::from("Quiet"))]);
    assert_eq!(heard("/w/wt-merged/a.rs\n").iter().filter(|day| day.is_err()).count(), 1);
}

#[test]
fn a_worktree_goes_whatever_is_in_it_and_its_branch_after_it() {
    let checkout = Location::from(CHECKOUT);
    let spoken = Git::worktrees()
        .into_iter()
        .filter_map(Worktree::gone)
        .flat_map(|worktree| [Git::spoken(&worktree.removal(&checkout)), Git::spoken(&worktree.deletion(&checkout))]);
    assert_eq!(
        spoken.collect::<Vec<String>>(),
        ["git worktree remove --force /w/wt-merged", "git branch -D area/merged"]
    );
    assert_eq!(Git::spoken(&Fetch::new(checkout)), "git fetch --prune origin");
}
