mod rerun;

use std::fmt;

use console_ports::Shown;
use newtype::{Newtype, Wrapping};

use design_messages::AgentId;
use file_ports::{Files, Kind, Location};
use gh_ports::PullNumber;
use grammar::shell::{Deletion, Directory, Edit, Edited, Editor, Interpreter, Plain, Target, Unreadable};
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
use rerun::Heading;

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
    Interpreted(Interpreter),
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
                let judging = Judging { ground, cwd: &ground.resolved(&self.cwd), scope };
                match judging.judged(input) {
                    Err(refusal) => Ended(Ok(Reply::Deny { reason: Shown::said(refusal) })).driven(tape),
                    Ok(None) => Ended(Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse)))).driven(tape),
                    Ok(Some(pull)) => Heading::new(pull, judging.checkout()).driven(tape),
                }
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

    fn judged(&self, input: &Input) -> Result<Option<PullNumber>, Refusal> {
        let line = input.command.clone().unwrap_or_default();
        let command = line.inner().as_str();
        let plain = Plain::read(command).map_err(Refusal::Unreadable)?;
        let refused = plain
            .unruled()
            .first()
            .map(|deletion| Refusal::Unruled(*deletion))
            .or_else(|| plain.interpreted().first().map(|interpreter| Refusal::Interpreted(*interpreter)))
            .or_else(|| plain.edits().iter().find_map(|edited| self.refusal(edited)))
            .or_else(|| match &self.scope {
                Scope::Lead => None,
                Scope::Bounded(bounds) => self.escaped(bounds, plain.named()),
                Scope::Unbriefed => Some(Refusal::Unbriefed),
            });
        refused.map_or_else(|| Ok(plain.merges().iter().find_map(|merged| self.ground.merged(merged))), Err)
    }

    fn checkout(&self) -> Location {
        let checkout = self.ground.local().checkout.as_ref().map(|checkout| self.ground.resolved(checkout));
        checkout.unwrap_or_else(|| self.cwd.clone()).inner().clone()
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
        let base = given.absolute().or_else(|| self.ground.directed(self.cwd, directory))?;
        Some(base.joined(&given).normalised())
    }

    fn expanded(&self, target: &Target) -> Option<Given> {
        self.ground.expanded(target)
    }

    fn placed(&self, path: &Place, repository: &Place) -> Placed {
        Placed { path: self.ground.rendered(path), repository: self.ground.rendered(repository) }
    }

    fn repository(&self, path: &Place) -> Option<Place> {
        let marker = Given::new(Location::from(Self::REPOSITORY));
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
            Refusal::Interpreted(interpreter) => write!(
                formatter,
                "Refused: `{interpreter}` is an interpreter, and agents' commands run none. Change files \
                 only with the Edit or Write tools, and inspect them with plain commands such as cat, grep, ls and \
                 git."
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
