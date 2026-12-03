mod rerun;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use console_ports::Shown;
use invariants::Ignoring;
use newtype::{Newtype, Wrapping};

use design_messages::AgentId;
use file_ports::{Kind, Location, Text};
use gh_ports::PullNumber;
use grammar::shell::{Deletion, Directory, Edit, Edited, Editor, Interpreter, Plain, Target, Unreadable};
use machine::{Answerer, Driven, Ended, Next, Played, Read, Stat, Tape, steps};
use transcript_ports::SessionId;

use super::super::Ground;
use super::bounds::Bounds;
use super::brief::Brief;
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Given, Kept, Local, Place, ShellLine};
use crate::{HookEvent, Outcome};
use rerun::Gate;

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
enum Denial {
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
struct Judging<'ground> {
    ground: &'ground Ground<'ground>,
    cwd: Place,
    scope: Scope,
    markers: BTreeMap<Place, Kind>,
}

#[derive(Debug)]
enum Verdict {
    Denied(Denial),
    Passed,
    Merging(PullNumber),
}

#[derive(Next, Debug)]
enum Probed<'ground> {
    Ended(Ended<Result<Reply<'static>, Failure>>),
    Locating(Locating<'ground>),
}

#[derive(Debug)]
enum Scope {
    Lead,
    Bounded(Bounds),
    Unbriefed,
}

impl Hook for Running {
    fn answered<'hook, A: Answerer>(
        &'hook self,
        ground: &'hook Ground<'hook>,
        tape: Tape<A>,
    ) -> Played<Result<Reply<'hook>, Failure>> {
        match &self.tool {
            Tool::Bash(input) => {
                let judging =
                    Judging { ground, cwd: ground.resolved(&self.cwd), scope: Scope::Lead, markers: BTreeMap::new() };
                let briefing = self.session.as_ref().zip(self.agent.as_ref());
                let read = briefing.map(|(session, agent)| Read(ground.subagent(session, agent).file()));
                let markers = Judging::plain(input).map_or_default(|plain| judging.markers(&plain));
                let stats = markers.iter().map(|marker| Stat(marker.file())).collect();
                Probing { briefing: read, markers: stats, running: self, input, judging }.driven(tape)
            }
            Tool::Agent(brief) => match brief.bounded() {
                Some(_briefed) => brief.told(ground, tape),
                None => Ended(Ok(Reply::Deny { reason: Shown::said(Denial::Unscoped) })).driven(tape),
            },
            Tool::SendMessage(brief) => brief.told(ground, tape),
        }
    }
}

#[steps]
impl<'ground> Judging<'ground> {
    #[asks(briefing: Option<Read>, markers: Vec<Stat>)]
    fn probing(
        running: &'ground Running,
        input: &'ground Input,
        judging: Judging<'ground>,
        briefing: Option<Result<Text, machine::Refusal>>,
        kinds: Vec<Kind>,
    ) -> Probed<'ground> {
        let scope = match (&running.agent, briefing, &running.session) {
            (Some(_agent), Some(read), Some(session)) => {
                let bounds =
                    read.ignoring(Ignored::Unbriefed).and_then(|text| Bounds::briefed(&text, judging.ground, session));
                bounds.map_or(Scope::Unbriefed, Scope::Bounded)
            }
            (Some(_agent), _, _) => Scope::Unbriefed,
            (None, _, _) => Scope::Lead,
        };
        let markers = Judging::plain(input).map_or_default(|plain| judging.markers(&plain));
        let judged = Judging { scope, markers: markers.into_iter().zip(kinds).collect(), ..judging };
        match judged.judged(input) {
            Verdict::Denied(denial) => Probed::Ended(Ended(Ok(Reply::Deny { reason: Shown::said(denial) }))),
            Verdict::Passed => Probed::Ended(Ended(Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse))))),
            Verdict::Merging(pull) => {
                let local = Read(judged.ground.kept(Kept::Local).file());
                Probed::Locating(Locating { local, judging: judged, pull })
            }
        }
    }

    #[asks(local: Read)]
    fn locating(judging: Judging<'ground>, pull: PullNumber, local: Result<Text, machine::Refusal>) -> Gate {
        let checkout = Local::heard(local).checkout.map(|given| judging.ground.resolved(&given));
        Gate::begun(pull, checkout.unwrap_or(judging.cwd).inner().clone())
    }

    const REPOSITORY: &'static str = ".git";

    fn plain(input: &Input) -> Option<Plain> {
        Plain::read(input.command.as_ref()?.inner()).ignoring(Ignored::Unprobed)
    }

    fn markers(&self, plain: &Plain) -> Vec<Place> {
        let marker = Given::new(Location::from(Self::REPOSITORY));
        let written = plain.edits().iter().flat_map(|edited| {
            let targets = match edited.edit() {
                Edit::InPlace(_) => Vec::new(),
                Edit::Wrote(written) => vec![written],
                Edit::Moved { sources, destination } => sources.iter().chain([destination]).collect(),
            };
            targets.into_iter().filter_map(|target| self.resolved(target, edited.directory()))
        });
        let ancestors = written.flat_map(|path| path.ancestors()).map(|directory| directory.joined(&marker));
        ancestors.collect::<BTreeSet<Place>>().into_iter().collect()
    }

    fn judged(&self, input: &Input) -> Verdict {
        let line = input.command.clone().unwrap_or_default();
        let command = line.inner().as_str();
        let plain = match Plain::read(command) {
            Ok(plain) => plain,
            Err(unreadable) => return Verdict::Denied(Denial::Unreadable(unreadable)),
        };
        let refused = plain
            .unruled()
            .first()
            .map(|deletion| Denial::Unruled(*deletion))
            .or_else(|| plain.interpreted().first().map(|interpreter| Denial::Interpreted(*interpreter)))
            .or_else(|| plain.edits().iter().find_map(|edited| self.refusal(edited)))
            .or_else(|| match &self.scope {
                Scope::Lead => None,
                Scope::Bounded(bounds) => self.escaped(bounds, plain.named()),
                Scope::Unbriefed => Some(Denial::Unbriefed),
            });
        let merging = || plain.merges().iter().find_map(|merged| self.ground.merged(merged));
        refused.map_or_else(|| merging().map_or(Verdict::Passed, Verdict::Merging), Verdict::Denied)
    }

    fn escaped(&self, bounds: &Bounds, named: &[Target]) -> Option<Denial> {
        let worktree = || self.ground.rendered(bounds.worktree());
        named.iter().find_map(|written| match self.expanded(written) {
            Some(given) => {
                let absolute = given.absolute()?.normalised();
                bounds
                    .outside(&absolute)
                    .map(|outside| Denial::Outside { path: self.ground.rendered(outside), worktree: worktree() })
            }
            None => Some(Denial::Unbounded { written: Written(written.to_string()), worktree: worktree() }),
        })
    }

    fn refusal(&self, edited: &Edited) -> Option<Denial> {
        let directory = edited.directory();
        let unresolved = |written: &Target| Denial::Unresolved { written: Written(written.to_string()) };
        match edited.edit() {
            Edit::InPlace(editor) => Some(Denial::InPlace(*editor)),
            Edit::Wrote(written) => match self.resolved(written, directory) {
                Some(path) => self.repository(&path).map(|repository| Denial::Wrote(self.placed(&path, &repository))),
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
                        Some(Denial::Moved(self.placed(&path, &repository)))
                    })
                })
            }
        }
    }

    fn resolved(&self, written: &Target, directory: &Directory) -> Option<Place> {
        let given = self.expanded(written)?;
        let base = given.absolute().or_else(|| self.ground.directed(&self.cwd, directory))?;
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
        let found =
            |directory: &Place| self.markers.get(&directory.joined(&marker)).is_some_and(|kind| *kind != Kind::Missing);
        path.ancestors().into_iter().find(found)
    }
}

impl fmt::Display for Denial {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Denial::Unreadable(unreadable) => write!(
                formatter,
                "Refused: this is not a plain command, so the harness cannot read it and would stall waiting for \
                 permission (it stopped at `{}`). Run plain commands only: words, literal arguments, quotes, \
                 $NAME, pipes and ; && ||, with `$(...)`, backticks and heredocs holding only such commands; no \
                 loops, conditionals, subshells, functions, arrays or arithmetic. Unroll the work into separate \
                 plain calls.",
                unreadable.span()
            ),
            Denial::Unruled(deletion) => write!(
                formatter,
                "Refused: `{deletion}` here is run through another command or on arguments that are not literal, so \
                 the harness cannot rule it out and stalls the call. Unroll it: list the targets first, then run \
                 each `{deletion}` as its own plain top-level command with literal paths."
            ),
            Denial::Interpreted(interpreter) => write!(
                formatter,
                "Refused: `{interpreter}` is an interpreter, and agents' commands run none. Change files \
                 only with the Edit or Write tools, and inspect them with plain commands such as cat, grep, ls and \
                 git."
            ),
            Denial::InPlace(editor) => write!(
                formatter,
                "Refused: `{editor}` edits a file in place. Edit files only with the Edit or Write tools."
            ),
            Denial::Wrote(Placed { path, repository }) => write!(
                formatter,
                "Refused: a shell write into {}, under the repository at {}. Write files there only with the Edit \
                 or Write tools.",
                path.inner().display(),
                repository.inner().display()
            ),
            Denial::Moved(Placed { path, repository }) => write!(
                formatter,
                "Refused: `mv` takes {} out of the repository at {}, and a move out of a repository is a delete. \
                 Use `git mv` to move it within the repository, or `git rm` to delete it.",
                path.inner().display(),
                repository.inner().display()
            ),
            Denial::Unresolved { written } => write!(
                formatter,
                "Refused: a shell write or move onto {}, whose path cannot be worked out (a variable that is \
                 not set, a glob or command output, or a `cd` whose target is unknown). Use absolute paths, or edit \
                 files with the Edit or Write tools.",
                written.inner()
            ),
            Denial::Outside { path, worktree } => write!(
                formatter,
                "Refused: {} is outside your worktree {}, your scratchpad, your background task outputs and the \
                 shared paths your brief names. Work only inside them.",
                path.inner().display(),
                worktree.inner().display()
            ),
            Denial::Unbounded { written, worktree } => write!(
                formatter,
                "Refused: {} cannot be worked out (a variable that is not set, a ~ or command output), so it \
                 may reach outside your worktree {}. Write the path out absolutely.",
                written.inner(),
                worktree.inner().display()
            ),
            Denial::Unbriefed => formatter.write_str(
                "Refused: no lead message carries a `Worktree: /absolute/path` line, and there is none in this \
                 transcript, so where your commands may reach is unknown. End your turn with BLOCKED and ask the lead \
                 to send that line, with a `Shared: /absolute/path` line for each read-only shared path.",
            ),
            Denial::Unscoped => formatter.write_str(
                "Refused: a new agent's brief must carry a `Worktree: /absolute/path` line naming the one directory \
                 its commands may work in, and a `Shared: /absolute/path` line for each read-only shared path it \
                 may read. Add them and spawn it again.",
            ),
        }
    }
}
