use std::ffi::OsStr;
use std::fmt;
use std::path::PathBuf;

use console_ports::{Environment, Shown};
use newtype::{Newtype, Wrapping};

use design_messages::AgentId;
use file_ports::{Files, Kind};
use grammar::shell::{Deletion, Directory, Edit, Edited, Editor, Plain, Target, Unreadable};
use machine::{Driven, Ended, Played, Tape};
use store_ports::Store;
use transcript_ports::SessionId;

use super::super::Ground;
use super::bounds::Bounds;
use super::brief::Brief;
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::{Given, Place, ShellLine};
use crate::{HookEvent, Outcome};

#[derive(Debug, serde::Deserialize)]
pub struct Running {
    #[serde(default)]
    cwd: Given,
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
    command: Option<ShellLine>,
}

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Written(String);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Refusal {
    Unreadable(Unreadable),
    Unruled(Deletion),
    InPlace(Editor),
    Wrote(Placed),
    Moved(Placed),
    Unresolved { written: Written },
    Outside { path: Given, worktree: Given },
    Unbounded { written: Written, worktree: Given },
    Unbriefed,
    Unscoped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Placed {
    path: Given,
    repository: Given,
}

#[derive(Debug)]
struct Judging<'ground, 'run, F: Files, S: Store> {
    ground: &'ground Ground<'run, F, S>,
    cwd: &'ground Place,
    scope: Scope,
}

#[derive(Debug)]
enum Scope {
    Lead,
    Bounded(Bounds),
    Unbriefed,
}

impl Hook for Running {
    fn answered<F: Files + Clone, S: Store>(
        &self,
        ground: &Ground<'_, F, S>,
        tape: Tape<'_>,
    ) -> Played<Result<Reply<'_>, Failure>> {
        match &self.tool {
            Tool::Bash(input) => {
                let scope = match &self.agent {
                    Some(agent) => {
                        let bounds = self.session.as_ref().and_then(|session| Bounds::briefed(ground, session, agent));
                        bounds.map_or(Scope::Unbriefed, Scope::Bounded)
                    }
                    None => Scope::Lead,
                };
                Ended(Ok(Judging { ground, cwd: &ground.resolved(&self.cwd), scope }.judged(input))).driven(tape)
            }
            Tool::Agent(brief) => match brief.bounded() {
                Some(_briefed) => brief.told(ground, tape),
                None => Ended(Ok(Reply::Deny { reason: Shown::said(Refusal::Unscoped) })).driven(tape),
            },
            Tool::SendMessage(brief) => brief.told(ground, tape),
        }
    }
}

impl<F: Files, S: Store> Judging<'_, '_, F, S> {
    const REPOSITORY: &'static str = ".git";

    fn judged(&self, input: &Input) -> Reply<'static> {
        let line = input.command.clone().unwrap_or_default();
        let command = line.inner().as_str();
        let refused = match Plain::read(command) {
            Ok(plain) => plain
                .unruled()
                .first()
                .map(|deletion| Refusal::Unruled(*deletion))
                .or_else(|| plain.edits().iter().find_map(|edited| self.refusal(edited)))
                .or_else(|| match &self.scope {
                    Scope::Lead => None,
                    Scope::Bounded(bounds) => self.escaped(bounds, plain.named()),
                    Scope::Unbriefed => Some(Refusal::Unbriefed),
                }),
            Err(unreadable) => Some(Refusal::Unreadable(unreadable)),
        };
        refused.map_or(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse)), |refusal| Reply::Deny {
            reason: Shown::said(refusal),
        })
    }

    fn escaped(&self, bounds: &Bounds, named: &[Target]) -> Option<Refusal> {
        let worktree = || self.ground.rendered(bounds.worktree());
        named.iter().find_map(|written| match self.expanded(written) {
            Some(given) => {
                let absolute = given.absolute()?.normalised();
                bounds
                    .outside(&absolute)
                    .map(|outside| Refusal::Outside { path: self.ground.rendered(outside), worktree: worktree() })
            }
            None => Some(Refusal::Unbounded { written: Written(written.to_string()), worktree: worktree() }),
        })
    }

    fn refusal(&self, edited: &Edited) -> Option<Refusal> {
        let directory = edited.directory();
        let unresolved = |written: &Target| Refusal::Unresolved { written: Written(written.to_string()) };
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

    fn resolved(&self, written: &Target, directory: &Directory) -> Option<Place> {
        let given = self.expanded(written)?;
        let base = given.absolute().or_else(|| match directory {
            Directory::Started => Some(self.cwd.clone()),
            Directory::Changed(steps) => {
                steps.iter().try_fold(self.cwd.clone(), |base, step| Some(base.joined(&self.expanded(step)?)))
            }
            Directory::Unknown => None,
        })?;
        Some(base.joined(&given).normalised())
    }

    fn expanded(&self, target: &Target) -> Option<Given> {
        let variables = self.ground.variables();
        let text = target.resolved(|name| {
            variables.variable(OsStr::new(name)).and_then(|value| value.to_str().map(str::to_owned))
        })?;
        Some(Given::new(PathBuf::from(text)))
    }

    fn placed(&self, path: &Place, repository: &Place) -> Placed {
        Placed { path: self.ground.rendered(path), repository: self.ground.rendered(repository) }
    }

    fn repository(&self, path: &Place) -> Option<Place> {
        let marker = Given::new(PathBuf::from(Self::REPOSITORY));
        path.ancestors().into_iter().find(|directory| self.ground.kind(&directory.joined(&marker)) != Kind::Missing)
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
                path.inner().display(),
                repository.inner().display()
            ),
            Refusal::Moved(Placed { path, repository }) => write!(
                formatter,
                "Refused: `mv` takes {} out of the repository at {}, and a move out of a repository is a delete. \
                 Use `git mv` to move it within the repository, or `git rm` to delete it.",
                path.inner().display(),
                repository.inner().display()
            ),
            Refusal::Unresolved { written } => write!(
                formatter,
                "Refused: a shell write or move onto {}, whose path cannot be worked out (a variable that is \
                 not set, a glob or command output, or a `cd` whose target is unknown). Use absolute paths, or edit \
                 files with the Edit or Write tools.",
                written.inner()
            ),
            Refusal::Outside { path, worktree } => write!(
                formatter,
                "Refused: {} is outside your worktree {}, your scratchpad, your background task outputs and the \
                 shared paths your brief names. Work only inside them.",
                path.inner().display(),
                worktree.inner().display()
            ),
            Refusal::Unbounded { written, worktree } => write!(
                formatter,
                "Refused: {} cannot be worked out (a variable that is not set, a ~ or command output), so it \
                 may reach outside your worktree {}. Write the path out absolutely.",
                written.inner(),
                worktree.inner().display()
            ),
            Refusal::Unbriefed => formatter.write_str(
                "Refused: no lead message carries a `Worktree: /absolute/path` line, and there is none in this \
                 transcript, so where your commands may reach is unknown. End your turn with BLOCKED and ask the lead \
                 to send that line, with a `Shared: /absolute/path` line for each read-only shared path.",
            ),
            Refusal::Unscoped => formatter.write_str(
                "Refused: a new agent's brief must carry a `Worktree: /absolute/path` line naming the one directory \
                 its commands may work in, and a `Shared: /absolute/path` line for each read-only shared path it \
                 may read. Add them and spawn it again.",
            ),
        }
    }
}
