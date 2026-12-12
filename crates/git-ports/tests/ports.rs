use git_ports::{Branch, Changes, Listing, Remote, Unbranched};
use grammar::Grammar;
use grammar::git::Worktree;
use grammar::report::BranchName;

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER: &str = "89abcdef0123456789abcdef0123456789abcdef";
const URL: &str = "git@github.com:Studio-Terza/meta-dev.git";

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
