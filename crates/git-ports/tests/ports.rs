use dispatch_ports::{Complained, DispatchFailure, Printed, Ran};
use file_ports::Location;
use git_ports::{
    Branch, Checkout, Checkouts, CommitSha, Diff, Homed, Log, Repository, Standing, Tip, Unbranched, Unhexed,
    WorktreeRemove,
};
use grammar::{Grammar, Listing};
use machine::{Answered, Asked, Request};
use newtype::Newtype;
use timer_ports::{Elapsed, Wall};

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER: &str = "89abcdef0123456789abcdef0123456789abcdef";
const BASE: &str = OTHER;
const NEITHER: &str = "1111111111111111111111111111111111111111";
const NOW: &str = "2026-12-12T00:00:00Z";
const DIFF: &str = "diff --git a/crates/one.rs b/crates/one.rs
index 1111111..2222222 100644
--- a/crates/one.rs
+++ b/crates/one.rs
@@ -12,7 +12,9 @@ fn thing() {
-was
+is
@@ -40 +42 @@
-was
+is
diff --git a/crates/new.rs b/crates/new.rs
new file mode 100644
--- /dev/null
+++ b/crates/new.rs
@@ -1,2 +1,3 @@
+fresh
diff --git a/crates/two.rs b/crates/two.rs
--- a/crates/two.rs
+++ b/crates/two.rs
@@ -3 +3 @@
-was
+is
";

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
    let read = |url: &str| Repository::read(url).map(|held| (held.owned(), held.named()));
    let named = |owner: &str, name: &str| Some((format!("owner={owner}"), format!("name={name}")));
    assert_eq!(read("https://github.com/Studio-Terza/basho.git\n"), named("Studio-Terza", "basho"));
    assert_eq!(read("https://github.com/Studio-Terza/basho"), named("Studio-Terza", "basho"));
    assert_eq!(read("git@github.com:owner/name.github.io.git\n"), named("owner", "name.github.io"));
    assert_eq!(read("https://gitlab.com/Studio-Terza/basho.git"), None);
    assert_eq!(read("Studio-Terza/basho"), None);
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
    assert_eq!(
        Repository::try_from(String::from("o/n.rs")).map_err(|why| why.to_string()),
        Repository::parsed("https://github.com/o/n.rs").map_err(|why| why.to_string())
    );
    assert_eq!(
        ["no-slash", "o/r/extra", "o.x/r", "/r", "o/", "o/r\n", "https://github.com/o/r", ""].map(spelled),
        [(); 8].map(|()| unowned())
    );
}

#[test]
fn a_worktree_listing_names_each_checkout_on_a_branch_with_its_head() {
    let checked = || -> Result<(), Unread> {
        let listed = format!(
            "worktree /w/wt-tests\nHEAD {HEAD}\nbranch refs/heads/architecture/own-tests\n\nworktree /w/wt-spill\nHEAD {OTHER}\ndetached\n\nworktree /w/main\nHEAD {OTHER}\nbranch refs/heads/main\n\nworktree /w/wt-next\nHEAD {OTHER}\nbranch refs/heads/area/next\n"
        );
        let read = Checkouts::listed;
        let at = |path: &str, branch: &str, head: &str| -> Result<Checkout, Unread> {
            Ok(Checkout::new(Location::from(path), Tip::new(branch.parse()?, head.parse()?)))
        };
        let named = vec![at("/w/wt-tests", "architecture/own-tests", HEAD)?, at("/w/wt-next", "area/next", OTHER)?];
        assert_eq!(named.iter().map(ToString::to_string).collect::<Vec<String>>(), ["/w/wt-tests", "/w/wt-next"]);
        assert_eq!(read(&listed), Ok(named));
        assert_eq!(read("worktree /w\nHEAD not-a-sha\nbranch refs/heads/area/a\n"), Ok(Vec::new()));
        assert_eq!(read(""), Ok(Vec::new()));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_checkout_is_removed_from_its_own_path_and_its_branch_from_the_repository_it_came_from() {
    let checked = || -> Result<(), Unread> {
        let git = Git::of()?;
        let checkout = Checkout::new(Location::from("/w/wt-next"), Tip::new("area/next".parse()?, HEAD.parse()?));
        assert_eq!(checkout.removal(), WorktreeRemove::Here { directory: Location::from("/w/wt-next") });
        let deletion = checkout.deletion(Location::from("/w"));
        assert_eq!(git.spoken(&deletion), ["git", "branch", "-D", "area/next"].map(String::from));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_tip_is_the_same_as_its_branch_at_one_head_moved_at_another_and_elsewhere_on_another_branch() {
    let checked = || -> Result<(), Unread> {
        let tip = |branch: &str, head: &str| -> Result<Tip, Unread> { Ok(Tip::new(branch.parse()?, head.parse()?)) };
        let held = tip("area/next", HEAD)?;
        let others = [tip("area/next", HEAD)?, tip("area/next", OTHER)?, tip("area/last", HEAD)?];
        assert_eq!(others.map(|other| held.against(&other)), [Standing::Same, Standing::Moved, Standing::Elsewhere]);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_diff_is_blamed_for_the_base_lines_each_of_its_hunks_changes() {
    let blamed = |diff: &str| -> Result<Vec<Vec<String>>, Unread> {
        let (git, base, directory) = (Git::of()?, BASE.parse()?, Location::from("/w"));
        let blames = Diff::read(diff).into_iter().flat_map(|read| read.blames(base, &directory));
        Ok(blames.map(|blame| git.spoken(&blame)).collect())
    };
    let checked = || -> Result<(), Unread> {
        let spoken = |range: &str, path: &str| {
            ["git", "blame", "-l", "-s", "-L", range, BASE, "--", path].map(String::from).to_vec()
        };
        assert_eq!(
            blamed(DIFF)?,
            [spoken("12,+7", "crates/one.rs"), spoken("40,+1", "crates/one.rs"), spoken("3,+1", "crates/two.rs")]
        );
        assert_eq!(blamed("@@ -1,2 +1,2 @@\n")?, Vec::<Vec<String>>::new());
        assert_eq!(blamed("--- a/crates/one.rs\n@@ -x,y +1,2 @@\n")?, Vec::<Vec<String>>::new());
        assert_eq!(blamed("")?, Vec::<Vec<String>>::new());
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_branch_is_an_area_and_a_topic_however_it_is_read_and_it_shows_what_it_read() {
    let spelled = |branch: Result<Branch, Unbranched>| {
        branch.map(|read| read.to_string()).map_err(|unbranched| unbranched.to_string())
    };
    let topic = || Ok(String::from("architecture/own-tests"));
    let unbranched = || Err(String::from("not a branch name of the form area/topic"));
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
    #[error(transparent)]
    Name(#[from] Unbranched),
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
        asking.heard(&[Answered::Ran(Elapsed::default(), vec![Ok(ran)])], self.now)
    }

    fn spoken<Asking: Request>(&self, asking: &Asking) -> Vec<String> {
        asking.asked(self.now).into_iter().flat_map(Git::words).collect()
    }

    fn words(asked: Asked) -> Vec<String> {
        match asked {
            Asked::Ran(calls) => calls
                .iter()
                .flat_map(|call| {
                    let command = call.command();
                    let words = [command.get_program()].into_iter().chain(command.get_args());
                    words.map(|word| word.to_string_lossy().into_owned()).collect::<Vec<String>>()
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
        let diff = Diff::read("--- a/crates/one.rs\n@@ -12,3 +12,4 @@\n").ok_or(Unread::Absent("diff"))?;
        let directory = Location::from("/w");
        let blame = diff.blames(BASE.parse()?, &directory).next().ok_or(Unread::Absent("hunk"))?;
        let spoken = ["git", "blame", "-l", "-s", "-L", "12,+3", BASE, "--", "crates/one.rs"];
        assert_eq!(git.spoken(&blame), spoken.map(String::from));
        let printed =
            format!("{HEAD} 12) fn thing() {{\n^{BASE} 13)     ran();\n{HEAD} 14) }}\nnothing\n^^{NEITHER} 15) x\n");
        assert_eq!(
            git.heard(&blame, &printed).map_err(|unheard| unheard.to_string()),
            Ok(vec![HEAD.parse()?, BASE.parse()?])
        );
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_log_asks_for_one_commit_s_message_and_hears_the_details_it_cites() {
    let checked = || -> Result<(), Unread> {
        let git = Git::of()?;
        let log = Log::new(HEAD.parse()?, Location::from("/w"));
        assert_eq!(git.spoken(&log), ["git", "log", "--no-walk", "--format=%B", HEAD].map(String::from));
        let printed = "Read the blame\n\nSpec: architecture#D7 (part)\n";
        let heard = git.heard(&log, printed).map(|cites| cites.to_string());
        assert_eq!(heard.map_err(|unheard| unheard.to_string()), Ok(String::from("spec: architecture#D7 (part)")));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}
