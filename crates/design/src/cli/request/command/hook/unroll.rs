use std::ffi::OsStr;
use std::fmt;
use std::path::{Component, Path, PathBuf};

use design_messages::AgentId;
use file_ports::{Files, Kind};
use grammar::shell::{Deletion, Directory, Edit, Edited, Editor, Plain, Target, Unreadable};
use store_ports::Store;
use transcript_ports::SessionId;

use super::super::Ground;
use super::super::crew::Tape;
use super::bounds::{Bounds, Since};
use super::brief::Brief;
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
use crate::{HookEvent, Outcome};

#[derive(Debug, serde::Deserialize)]
pub struct Running {
    #[serde(default)]
    cwd: PathBuf,
    #[serde(rename = "agent_id", default)]
    agent: Option<AgentId>,
    #[serde(rename = "session_id", default)]
    session: Option<SessionId>,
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
    Outside { path: PathBuf, worktree: PathBuf },
    Unbounded { written: String, worktree: PathBuf },
    Unbriefed(Since),
    Unscoped,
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
    scope: Scope,
}

#[derive(Debug)]
enum Scope {
    Lead,
    Bounded(Bounds),
    Unbriefed(Since),
}

impl Hook for Running {
    fn answered<F: Files + Clone, S: Store>(
        &self,
        ground: &Ground<'_, F, S>,
        tape: &Tape<'_>,
    ) -> Result<Reply<'_>, Failure> {
        match &self.tool {
            Tool::Bash(input) => {
                let scope = match &self.agent {
                    Some(agent) => {
                        let briefed = self
                            .session
                            .as_ref()
                            .map_or(Err(Since::Start), |session| Bounds::briefed(ground, session, agent));
                        match briefed {
                            Ok(bounds) => Scope::Bounded(bounds),
                            Err(since) => Scope::Unbriefed(since),
                        }
                    }
                    None => Scope::Lead,
                };
                Ok(Judging { ground, cwd: &ground.resolved(&self.cwd), scope }.judged(input))
            }
            Tool::Agent(brief) => match brief.bounded() {
                Some(_briefed) => brief.told(ground, tape),
                None => Ok(Reply::Deny { reason: Refusal::Unscoped.to_string() }),
            },
            Tool::SendMessage(brief) => brief.told(ground, tape),
        }
    }
}

impl<F: Files, S: Store> Judging<'_, '_, F, S> {
    const REPOSITORY: &'static str = ".git";

    fn judged(&self, input: &Input) -> Reply<'static> {
        let command = input.command.as_deref().unwrap_or_default();
        let refused = match Plain::read(command) {
            Ok(plain) => plain
                .unruled()
                .first()
                .map(|deletion| Refusal::Unruled(*deletion))
                .or_else(|| plain.edits().iter().find_map(|edited| self.refusal(edited)))
                .or_else(|| match &self.scope {
                    Scope::Lead => None,
                    Scope::Bounded(bounds) => self.escaped(bounds, plain.named()),
                    Scope::Unbriefed(since) => Some(Refusal::Unbriefed(*since)),
                }),
            Err(unreadable) => Some(Refusal::Unreadable(unreadable)),
        };
        refused.map_or(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse)), |refusal| Reply::Deny {
            reason: refusal.to_string(),
        })
    }

    fn escaped(&self, bounds: &Bounds, named: &[Target]) -> Option<Refusal> {
        let worktree = || self.ground.rendered(bounds.worktree()).to_path_buf();
        named.iter().find_map(|written| match self.expanded(written) {
            Some(text) => {
                let path = Self::folded(Path::new(&text));
                let absolute = path.is_absolute().then_some(path)?;
                bounds.outside(&absolute).map(|outside| Refusal::Outside {
                    path: self.ground.rendered(outside).to_path_buf(),
                    worktree: worktree(),
                })
            }
            None => Some(Refusal::Unbounded { written: written.to_string(), worktree: worktree() }),
        })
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
        target
            .resolved(|name| self.ground.variable(OsStr::new(name)).and_then(|value| value.to_str().map(str::to_owned)))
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
            Refusal::Outside { path, worktree } => write!(
                formatter,
                "Refused: {} is outside your worktree {}, your scratchpad and the shared paths your brief names. \
                 Work only inside them.",
                path.display(),
                worktree.display()
            ),
            Refusal::Unbounded { written, worktree } => write!(
                formatter,
                "Refused: {written} cannot be worked out (a variable that is not set, a ~ or command output), so it \
                 may reach outside your worktree {}. Write the path out absolutely.",
                worktree.display()
            ),
            Refusal::Unbriefed(Since::Start) => formatter.write_str(
                "Refused: no lead message carries a `Worktree: /absolute/path` line, and there is none in this \
                 transcript, so where your commands may reach is unknown. End your turn with BLOCKED and ask the lead \
                 to send that line, with a `Shared: /absolute/path` line for each read-only shared path.",
            ),
            Refusal::Unbriefed(Since::Summary) => formatter.write_str(
                "Refused: no lead message carries a `Worktree: /absolute/path` line since this session's continuation \
                 summary, so where your commands may reach is unknown. End your turn with BLOCKED and ask the lead to \
                 send that line again, with a `Shared: /absolute/path` line for each read-only shared path.",
            ),
            Refusal::Unscoped => formatter.write_str(
                "Refused: a new agent's brief must carry a `Worktree: /absolute/path` line naming the one directory \
                 its commands may work in, and a `Shared: /absolute/path` line for each read-only shared path it \
                 may read. Add them and spawn it again.",
            ),
        }
    }
}
