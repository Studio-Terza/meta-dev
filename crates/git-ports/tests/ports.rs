use std::fmt::Display;

use digest_ports::Unhexed;
use dispatch_ports::Ran;
use file_ports::{Joint, Location, Text};
use git_ports::{Blame, Branch, CommitSha, Log, OriginRemote, Unbranched, WorktreeList};
use grammar::Grammar;
use grammar::git::{Hunks, Worktree};
use grammar::report::BranchName;
use machine::{Answered, Asked, Request};
use timer_ports::{Elapsed, Unstamped, Wall};

#[derive(derive_more::Display, Clone, Copy, Debug)]
enum Named {
    #[display("0123456789abcdef0123456789abcdef01234567")]
    Newest,
    #[display("89abcdef0123456789abcdef0123456789abcdef")]
    Oldest,
    #[display("2026-12-12T00:00:00Z")]
    Now,
    #[display("/w")]
    Here,
}

#[derive(Debug, thiserror::Error)]
enum Unread {
    #[error(transparent)]
    Hex(#[from] Unhexed),
    #[error(transparent)]
    Unstamped(#[from] Unstamped),
    #[error("the fixtures name no {0}")]
    Absent(Text),
}

#[derive(Debug)]
struct Git {
    now: Wall,
}

impl Git {
    fn of() -> Result<Git, Unread> {
        Ok(Git { now: Named::Now.to_string().parse()? })
    }

    fn here() -> Location {
        Location::from(Named::Here.to_string())
    }

    fn heard<Asking: Request>(&self, asking: &Asking, printed: impl Display) -> Asking::Answer {
        let ran = Ran::Succeeded(Text::told(&printed));
        asking.heard(&Answered::Ran(Elapsed::default(), vec![Ok(ran)]), self.now)
    }

    fn spoken<Asking: Request>(&self, asking: &Asking) -> Vec<Text> {
        match asking.asked(self.now) {
            Asked::Ran(calls) => calls
                .iter()
                .flat_map(|call| {
                    call.made(|program, arguments, _fed| {
                        [program].into_iter().chain(arguments).map(Text::told).collect::<Vec<Text>>()
                    })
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
            | Asked::Unlocked(..)
            | Asked::All(..) => Vec::new(),
        }
    }
}

#[test]
fn the_origin_is_the_repository_its_url_names() {
    let checked = || -> Result<(), Unread> {
        let git = Git::of()?;
        let heard = |printed: &str| {
            let remote = git.heard(&OriginRemote { directory: Git::here() }, printed);
            remote.is_ok_and(|read| read.made(|slug| slug.owner == Text::from("o") && slug.name == Text::from("n")))
        };
        assert_eq!(["git@github.com:o/n.git\n", "https://github.com/o/n", ""].map(heard), [true, true, false]);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_worktree_listing_names_each_checkout_with_the_head_and_branch_it_is_on() {
    let checked = || -> Result<(), Unread> {
        let git = Git::of()?;
        let [newest, oldest] = [Named::Newest, Named::Oldest].map(|said| said.to_string());
        let printed = format!(
            "worktree /scraps/wt-tests\nHEAD {newest}\nbranch refs/heads/architecture/own-tests\n\nworktree /scraps/wt-spill\nHEAD {oldest}\ndetached\n"
        );
        let shown = |worktree: &Worktree| {
            worktree.made(|path, head, branch| format!("{path} {head:?} {:?}", branch.map(ToString::to_string)))
        };
        let heard = |listed: &str| {
            let listing = git.heard(&WorktreeList { directory: Git::here() }, listed);
            listing.map(|read| read.listed().iter().map(shown).collect::<Vec<String>>()).map_err(|why| why.to_string())
        };
        assert_eq!(
            heard(&printed),
            Ok(vec![
                format!("/scraps/wt-tests Some({newest:?}) Some(\"architecture/own-tests\")"),
                format!("/scraps/wt-spill Some({oldest:?}) None"),
            ])
        );
        assert_eq!(heard(""), Ok(Vec::new()));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_branch_is_an_area_and_a_topic_however_it_is_read_and_it_shows_what_it_read() {
    let spelled = |branch: Result<Branch, Unbranched>| {
        branch.map(|read| read.to_string()).map_err(|unbranched| unbranched.to_string())
    };
    let parsed = |printed: &str| spelled(Branch::parsed(&Text::from(printed)));
    let topic = || Ok(String::from("architecture/own-tests"));
    let unbranched = || Err(String::from("not a branch name of the form area/topic"));
    let named = BranchName::read(&Text::from("architecture/own-tests")).map(Branch::from);
    assert_eq!(named.as_ref().map(Branch::to_string), Some(String::from("architecture/own-tests")));
    assert_eq!(Branch::read(&Text::from("architecture/own-tests\n")), named);
    assert_eq!(spelled("architecture/own-tests".parse::<Branch>()), topic());
    assert_eq!(parsed("architecture/own-tests\nanother/branch\n"), topic());
    assert_eq!(parsed("main"), unbranched());
    assert_eq!(parsed(""), unbranched());
    assert_eq!(spelled("a branch with spaces".parse::<Branch>()), unbranched());
}

#[test]
fn a_commit_sha_is_forty_hexadecimal_digits_and_shows_them_back() {
    let read = |text: &str| text.parse::<CommitSha>().map(Text::from).map_err(|why| why.to_string());
    let spelled = [Named::Newest, Named::Oldest].map(|said| said.to_string());
    assert_eq!(spelled.each_ref().map(|sha| read(sha)), spelled.map(Text::new).map(Ok));
    assert!(read("0123456789abcdef").is_err());
    assert!(read("the head of the branch").is_err());
}

#[test]
fn a_blame_asks_for_one_hunk_s_range_at_one_base_and_hears_the_commit_of_each_line() {
    let checked = || -> Result<(), Unread> {
        let git = Git::of()?;
        let hunks = Hunks::read(&Text::from("--- a/crates/one.rs\n@@ -12,3 +12,4 @@\n"));
        let hunk =
            hunks.as_ref().and_then(|read| read.listed().first()).ok_or_else(|| Unread::Absent(Text::from("hunk")))?;
        let [newest, oldest] = [Named::Newest, Named::Oldest].map(|said| said.to_string());
        let based = oldest.parse()?;
        let blame = hunk.made(|path, range| Blame { range, base: based, path: path.clone(), directory: Git::here() });
        let spoken = ["git", "blame", "-l", "-s", "-L", "12,+3", &oldest, "--", "crates/one.rs"];
        assert_eq!(git.spoken(&blame), spoken.map(Text::from));
        let printed = format!("{newest} 12) fn thing() {{\n^{oldest} 13)     ran();\n{newest} 14) }}\n");
        let blamed = git.heard(&blame, &printed).map(|heard| Joint::Words.joining(heard.listed()));
        assert_eq!(blamed.map_err(|unheard| unheard.to_string()), Ok(Text::new(format!("{newest} {oldest} {newest}"))));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_log_asks_for_one_commit_s_message_and_hears_it_whole() {
    let checked = || -> Result<(), Unread> {
        let git = Git::of()?;
        let newest = Named::Newest.to_string();
        let log = Log { commit: newest.parse()?, directory: Git::here() };
        assert_eq!(git.spoken(&log), ["git", "log", "--no-walk", "--format=%B", &newest].map(Text::from));
        let printed = "Read the blame\n\nSpec: architecture#D7 (part)\n";
        let heard = git.heard(&log, printed).map(|logged| logged.said(ToString::to_string));
        assert_eq!(heard.map_err(|unheard| unheard.to_string()), Ok(String::from(printed)));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}
