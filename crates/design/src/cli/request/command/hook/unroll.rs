use std::fmt;
use std::path::{Component, Path, PathBuf};

use design_messages::{MergeQueue, PullNumber};
use file_ports::{Files, Kind};
use grammar::shell::{Deletion, Directory, Edit, Edited, Editor, Merged, Plain, Target, Unreadable};
use store_ports::Store;

use super::super::Ground;
use super::super::crew::Tape;
use super::brief::Brief;
use super::reply::{Hook, Reply};
use super::subagent::{Ci, Hub, Unlisted};
use crate::cli::failure::Failure;
use crate::{HookEvent, Outcome};

#[derive(Debug, serde::Deserialize)]
pub struct Running {
    #[serde(default)]
    cwd: PathBuf,
    #[serde(flatten)]
    tool: Tool,
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "tool_name", content = "tool_input")]
enum Tool {
    Bash(Input),
    Agent(Brief),
    SendMessage(Brief),
}

#[derive(Debug, Default, serde::Deserialize)]
struct Input {
    #[serde(default)]
    command: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Refusal {
    Unreadable(Unreadable),
    Unruled(Deletion),
    InPlace(Editor),
    Wrote(Placed),
    Moved(Placed),
    Unresolved { written: String },
    Unnamed { written: Option<String> },
    Held { pull: PullNumber, earlier: PullNumber },
    Unlisted { pull: PullNumber },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Placed {
    path: PathBuf,
    repository: PathBuf,
}

#[derive(Debug)]
struct Judging<'ground, 'run, F: Files, S: Store> {
    ground: &'ground Ground<'run, F, S>,
    cwd: &'ground Path,
}

impl Hook for Running {
    fn answered<F: Files + Clone, S: Store>(
        &self,
        ground: &Ground<'_, F, S>,
        tape: &Tape<'_>,
    ) -> Result<Reply<'_>, Failure> {
        match &self.tool {
            Tool::Bash(input) => Judging { ground, cwd: &ground.resolved(&self.cwd) }.judged(input, tape),
            Tool::Agent(brief) | Tool::SendMessage(brief) => brief.told(ground, tape),
        }
    }
}

impl<F: Files, S: Store> Judging<'_, '_, F, S> {
    const REPOSITORY: &'static str = ".git";

    fn judged(&self, input: &Input, tape: &Tape<'_>) -> Result<Reply<'static>, Failure> {
        let command = input.command.as_deref().unwrap_or_default();
        let refused = match Plain::read(command) {
            Ok(plain) => {
                let unsafe_edit = plain
                    .unruled()
                    .first()
                    .map(|deletion| Refusal::Unruled(*deletion))
                    .or_else(|| plain.edits().iter().find_map(|edited| self.refusal(edited)));
                match unsafe_edit {
                    Some(refusal) => Some(refusal),
                    None => self.queued(plain.merges(), tape)?,
                }
            }
            Err(unreadable) => Some(Refusal::Unreadable(unreadable)),
        };
        Ok(refused.map_or(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse)), |refusal| Reply::Deny {
            reason: refusal.to_string(),
        }))
    }

    fn queued(&self, merges: &[Merged], tape: &Tape<'_>) -> Result<Option<Refusal>, Failure> {
        merges.iter().try_fold(None, |refused, merged| match refused {
            Some(refusal) => Ok(Some(refusal)),
            None => match self.ground.merged(merged) {
                Some(pull) => self.held(pull, tape),
                None => Ok(Some(Refusal::Unnamed { written: merged.pull().map(ToString::to_string) })),
            },
        })
    }

    fn held(&self, pull: PullNumber, tape: &Tape<'_>) -> Result<Option<Refusal>, Failure> {
        let queue = self.ground.store().read(MergeQueue)?;
        let ahead: Vec<PullNumber> = queue.into_iter().take_while(|queued| *queued != pull).collect();
        let local = self.ground.local();
        match (ahead.first(), local.repository()) {
            (Some(_first), Some(repository)) => {
                let hub = Hub::new(self.cwd, repository);
                match hub.open(tape)? {
                    Ok(open) => {
                        ahead.iter().filter(|earlier| open.contains(earlier)).try_fold(None, |held, earlier| match held
                        {
                            Some(refusal) => Ok(Some(refusal)),
                            None => Ok((hub.ci(tape, *earlier)? == Ci::Running)
                                .then_some(Refusal::Held { pull, earlier: *earlier })),
                        })
                    }
                    Err(Unlisted) => Ok(Some(Refusal::Unlisted { pull })),
                }
            }
            (None, _) | (_, None) => Ok(None),
        }
    }

    fn refusal(&self, edited: &Edited) -> Option<Refusal> {
        let directory = edited.directory();
        let unresolved = |written: &Target| Refusal::Unresolved { written: written.to_string() };
        match edited.edit() {
            Edit::InPlace(editor) => Some(Refusal::InPlace(*editor)),
            Edit::Wrote(written) => match self.resolved(written, directory) {
                Some(path) => self.repository(&path).map(|repository| Refusal::Wrote(self.placed(&path, &repository))),
                None => Some(unresolved(written)),
            },
            Edit::Moved { sources, destination } => {
                let blind = sources
                    .iter()
                    .chain([destination])
                    .find(|written| self.resolved(written, directory).is_none())
                    .map(unresolved);
                let landing = self.resolved(destination, directory).and_then(|path| self.repository(&path));
                blind.or_else(|| {
                    sources.iter().filter_map(|source| self.resolved(source, directory)).find_map(|path| {
                        let repository = self.repository(&path).filter(|held| landing.as_ref() != Some(held))?;
                        Some(Refusal::Moved(self.placed(&path, &repository)))
                    })
                })
            }
        }
    }

    fn resolved(&self, written: &Target, directory: &Directory) -> Option<PathBuf> {
        let path = self.expanded(written)?;
        let absolute = Path::new(&path).is_absolute().then(PathBuf::new);
        let base = absolute.or_else(|| match directory {
            Directory::Started => Some(self.cwd.to_path_buf()),
            Directory::Changed(steps) => {
                steps.iter().try_fold(self.cwd.to_path_buf(), |base, step| Some(base.join(self.expanded(step)?)))
            }
            Directory::Unknown => None,
        })?;
        Some(Self::folded(&base.join(path)))
    }

    fn expanded(&self, target: &Target) -> Option<String> {
        self.ground.expanded(target)
    }

    fn folded(path: &Path) -> PathBuf {
        path.components().fold(PathBuf::new(), |resolved, component| match component {
            Component::ParentDir => resolved.parent().map(Path::to_path_buf).unwrap_or(resolved),
            Component::CurDir => resolved,
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => resolved.join(component),
        })
    }

    fn placed(&self, path: &Path, repository: &Path) -> Placed {
        let rendered = |given| self.ground.rendered(given).to_path_buf();
        Placed { path: rendered(path), repository: rendered(repository) }
    }

    fn repository(&self, path: &Path) -> Option<PathBuf> {
        path.ancestors()
            .find(|directory| self.ground.kind(&directory.join(Self::REPOSITORY)) != Kind::Missing)
            .map(Path::to_path_buf)
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Unreadable(unreadable) => write!(
                formatter,
                "Refused: this is not a plain command, so the harness cannot read it and would stall waiting for \
                 permission (it stopped at `{}`). Run plain commands only: words, literal arguments, quotes, \
                 $NAME, pipes and ; && ||, with `$(...)`, backticks and heredocs holding only such commands; no \
                 loops, conditionals, subshells, functions, arrays or arithmetic. Unroll the work into separate \
                 plain calls.",
                unreadable.span()
            ),
            Refusal::Unruled(deletion) => write!(
                formatter,
                "Refused: `{deletion}` here is run through another command or on arguments that are not literal, so \
                 the harness cannot rule it out and stalls the call. Unroll it: list the targets first, then run \
                 each `{deletion}` as its own plain top-level command with literal paths."
            ),
            Refusal::InPlace(editor) => write!(
                formatter,
                "Refused: `{editor}` edits a file in place. Edit files only with the Edit or Write tools."
            ),
            Refusal::Wrote(Placed { path, repository }) => write!(
                formatter,
                "Refused: a shell write into {}, under the repository at {}. Write files there only with the Edit \
                 or Write tools.",
                path.display(),
                repository.display()
            ),
            Refusal::Moved(Placed { path, repository }) => write!(
                formatter,
                "Refused: `mv` takes {} out of the repository at {}, and a move out of a repository is a delete. \
                 Use `git mv` to move it within the repository, or `git rm` to delete it.",
                path.display(),
                repository.display()
            ),
            Refusal::Unresolved { written } => write!(
                formatter,
                "Refused: a shell write or move onto {written}, whose path cannot be worked out (a variable that is \
                 not set, a glob or command output, or a `cd` whose target is unknown). Use absolute paths, or edit \
                 files with the Edit or Write tools."
            ),
            Refusal::Unnamed { written } => {
                write!(formatter, "Refused: this `gh pr merge` names no pull request by number")?;
                written.as_ref().map_or(Ok(()), |word| write!(formatter, " (`{word}` does not read as one)"))?;
                write!(formatter, ", so the merge queue cannot place it. Name the pull request by its number.")
            }
            Refusal::Held { pull, earlier } => write!(
                formatter,
                "Refused: #{earlier} is ahead of #{pull} in the merge queue, since its agent reported DONE first, \
                 and CI is still running on its head. Merge #{earlier} once it is green; #{pull} may merge once \
                 #{earlier} merges or its CI fails."
            ),
            Refusal::Unlisted { pull } => write!(
                formatter,
                "Refused: the open pull requests could not be listed, so the merge queue cannot tell whether one \
                 ahead of #{pull} still has CI running. Retry the merge."
            ),
        }
    }
}
