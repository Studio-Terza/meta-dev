#![deny(clippy::wildcard_enum_match_arm)]

mod homes;
mod repository;
mod worktree;

pub use homes::Homed;
pub use repository::{Repository, Unowned};
pub use worktree::{BranchDelete, Fetch, Moving, Quiet, QuietDay, Worktree, WorktreeList, WorktreeRemove};

#[derive(Debug)]
struct Git;

impl Git {
    const PROGRAM: &'static str = "git";
    const QUICK: u32 = 60;
    const NETWORK: u32 = 120;
}
