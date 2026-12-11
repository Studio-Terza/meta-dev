mod rerun;

use std::collections::{BTreeMap, BTreeSet};

use console_ports::Shown;
use invariants::Ignoring;
use json_ports::{JsonFailure, Raw};
use newtype::{Newtype, Serialize, Wrapping};

use file_ports::{Kind, Location, Text};
use gh_ports::{PullNumber, Repository};
use grammar::shell::{Directory, Edit, Edited, Plain, Reach, Target};
use machine::{Answerer, Driven, Ended, Next, Played, Read, Stat, State, Tape};
use transcript_ports::{AgentId, SessionId};

use super::super::Ground;
use super::bounds::Bounds;
use super::brief::Brief;
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Encoded, Given, Kept, Line, Local, Place, ShellLine};
use crate::{HookEvent, Outcome};
use rerun::{Gate, Merging};

#[derive(Debug, serde::Deserialize)]
#[serde(try_from = "Arrived")]
pub struct Running {
    cwd: Given,
    agent: Option<AgentId>,
    session: Option<SessionId>,
    tool: Tool,
}

#[derive(Debug, serde::Deserialize)]
struct Arrived {
    #[serde(default)]
    cwd: Given,
    #[serde(rename = "agent_id", default)]
    agent: Option<AgentId>,
    #[serde(rename = "session_id", default)]
    session: Option<SessionId>,
    tool_name: Named,
    tool_input: Raw,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
enum Named {
    Bash,
    Agent,
    SendMessage,
}

#[derive(Debug)]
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

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq)]
struct Written(String);

#[derive(newtype::Ours, serde::Serialize, strum::IntoStaticStr, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Denial {
    #[strum(serialize = "Refused: this is not a plain command, so the harness cannot read it and would stall waiting \
                         for permission; below is where it stopped. Run plain commands only: words, literal \
                         arguments, quotes, $NAME, pipes and ; && ||, with `$(...)`, backticks and heredocs holding \
                         only such commands; no loops, conditionals, subshells, functions, arrays or arithmetic. \
                         Unroll the work into separate plain calls.")]
    Unreadable(Line),
    #[strum(serialize = "Refused: the deletion below is run through another command or on arguments that are not \
                         literal, so the harness cannot rule it out and stalls the call. Unroll it: list the targets \
                         first, then run each deletion as its own plain top-level command with literal paths.")]
    Unruled(Line),
    #[strum(serialize = "Refused: the program below is an interpreter, and agents' commands run none. Change files \
                         only with the Edit or Write tools, and inspect them with plain commands such as cat, grep, \
                         ls and git.")]
    Interpreted(Line),
    #[strum(serialize = "Refused: the program below edits a file in place. Edit files only with the Edit or Write \
                         tools.")]
    InPlace(Line),
    #[strum(serialize = "Refused: a shell write into the path below, under its repository. Write files there only \
                         with the Edit or Write tools.")]
    Wrote(Placed),
    #[strum(serialize = "Refused: `mv` takes the path below out of its repository, and a move out of a repository \
                         is a delete. Use `git mv` to move it within the repository, or `git rm` to delete it.")]
    Moved(Placed),
    #[strum(serialize = "Refused: a shell write or move onto the path below, which cannot be worked out (a variable \
                         that is not set, a glob or command output, or a `cd` whose target is unknown). Use absolute \
                         paths, or edit files with the Edit or Write tools.")]
    Unresolved { written: Written },
    #[strum(serialize = "Refused: the path below is outside your worktree, your scratchpad, your background task \
                         outputs and the shared paths your brief names. Work only inside them.")]
    Outside { path: Given, worktree: Given },
    #[strum(serialize = "Refused: the path below cannot be worked out (a variable that is not set, a ~ or command \
                         output), so it may reach outside your worktree. Write the path out absolutely.")]
    Unbounded { written: Written, worktree: Given },
    #[strum(serialize = "Refused: no lead message carries a `Worktree: /absolute/path` line, and there is none in \
                         this transcript, so where your commands may reach is unknown. End your turn with BLOCKED \
                         and ask the lead to send that line, with a `Shared: /absolute/path` line for each read-only \
                         shared path.")]
    Unbriefed,
    #[strum(serialize = "Refused: a new agent's brief must carry a `Worktree: /absolute/path` line naming the one \
                         directory its commands may work in, and a `Shared: /absolute/path` line for each read-only \
                         shared path it may read. Add them and spawn it again.")]
    Unscoped,
    #[strum(serialize = "Refused: the merge of the pull request below names no repository it can read, so the gate \
                         cannot tell whose pull request it would check. Name it: gh pr merge <number> -R \
                         <owner>/<name>.")]
    Unowned { pull: PullNumber },
}

#[derive(newtype::Ours, serde::Serialize, Clone, Debug, PartialEq, Eq)]
struct Placed {
    path: Given,
    repository: Given,
}

#[derive(Debug)]
struct Judging<'ground> {
    ground: &'ground Ground,
    cwd: Place,
    scope: Scope,
    markers: BTreeMap<Place, Kind>,
}

#[derive(Debug)]
enum Verdict {
    Denied(Denial),
    Passed,
    Merging(PullNumber, Repository),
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

impl TryFrom<Arrived> for Running {
    type Error = JsonFailure;

    fn try_from(arrived: Arrived) -> Result<Running, JsonFailure> {
        let Arrived { cwd, agent, session, tool_name, tool_input } = arrived;
        let tool = match tool_name {
            Named::Bash => Tool::Bash(tool_input.decoded()?),
            Named::Agent => Tool::Agent(tool_input.decoded()?),
            Named::SendMessage => Tool::SendMessage(tool_input.decoded()?),
        };
        Ok(Running { cwd, agent, session, tool })
    }
}

impl Hook for Running {
    fn answered<'hook, A: Answerer>(
        &'hook self,
        ground: &'hook Ground,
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
                None => Ended(Ok(Reply::Deny { reason: Denial::Unscoped.shown() })).driven(tape),
            },
            Tool::SendMessage(brief) => brief.told(ground, tape),
        }
    }
}

#[derive(State, Debug)]
#[state(Next = Probed<'ground>, by = Judging::probing)]
struct Probing<'ground> {
    #[asks]
    briefing: Option<Read>,
    #[asks]
    markers: Vec<Stat>,
    running: &'ground Running,
    input: &'ground Input,
    judging: Judging<'ground>,
}

#[derive(State, Debug)]
#[state(Next = Gate, by = Judging::locating)]
struct Locating<'ground> {
    #[asks]
    local: Read,
    judging: Judging<'ground>,
    pull: PullNumber,
    repository: Repository,
}

impl<'ground> Judging<'ground> {
    fn probing(
        state: Probing<'ground>,
        briefing: Option<Result<Text, machine::Refusal>>,
        kinds: Vec<Kind>,
    ) -> Probed<'ground> {
        let Probing { running, input, judging, .. } = state;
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
            Verdict::Denied(denial) => Probed::Ended(Ended(Ok(Reply::Deny { reason: denial.shown() }))),
            Verdict::Passed => Probed::Ended(Ended(Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse))))),
            Verdict::Merging(pull, repository) => {
                let local = Read(judged.ground.kept(Kept::Local).file());
                Probed::Locating(Locating { local, judging: judged, pull, repository })
            }
        }
    }

    fn locating(state: Locating<'ground>, read: Result<Text, machine::Refusal>) -> Gate {
        let Locating { judging, pull, repository, .. } = state;
        let local = Local::heard(read);
        let ground = judging.ground;
        let checkout = local.checkout.map(|given| ground.resolved(&given)).unwrap_or(judging.cwd);
        let specs = local.specs.map(|given| ground.resolved(&given));
        let queue = local.queue.map(|given| ground.resolved(&given));
        let from = ground.rendered(&checkout);
        Gate::begun(Merging { pull, repository, directory: checkout.inner().clone(), specs, queue, from })
    }

    const REPOSITORY: &'static str = ".git";

    fn plain(input: &Input) -> Option<Plain> {
        Plain::read(input.command.as_ref()?.inner(), Reach::Plain).ignoring(Ignored::Unprobed)
    }

    fn markers(&self, plain: &Plain) -> Vec<Place> {
        let marker = Given::new(Location::from(Self::REPOSITORY));
        let written = plain.edits().iter().flat_map(|edited| {
            edited.made(|edit, directory| {
                let targets = match edit {
                    Edit::InPlace(_) => Vec::new(),
                    Edit::Wrote(written) => vec![written],
                    Edit::Moved { sources, destination } => sources.iter().chain([destination]).collect(),
                };
                let placed: Vec<Place> =
                    targets.into_iter().filter_map(|target| self.resolved(target, directory)).collect();
                placed
            })
        });
        let ancestors = written.flat_map(|path| path.ancestors()).map(|directory| directory.joined(&marker));
        ancestors.collect::<BTreeSet<Place>>().into_iter().collect()
    }

    fn judged(&self, input: &Input) -> Verdict {
        let line = input.command.clone().unwrap_or_default();
        let command = line.inner().as_str();
        let plain = match Plain::read(command, Reach::Plain) {
            Ok(plain) => plain,
            Err(unreadable) => return Verdict::Denied(Denial::Unreadable(Line::new(unreadable.span().to_owned()))),
        };
        let refused = plain
            .unruled()
            .first()
            .map(|deletion| Denial::Unruled(Line::new(deletion.to_string())))
            .or_else(|| plain.interpreted().first().map(|program| Denial::Interpreted(Line::new(program.to_string()))))
            .or_else(|| plain.edits().iter().find_map(|edited| self.refusal(edited)))
            .or_else(|| match &self.scope {
                Scope::Lead => None,
                Scope::Bounded(bounds) => self.escaped(bounds, plain.named()),
                Scope::Unbriefed => Some(Denial::Unbriefed),
            });
        let merging = || {
            let (pull, merged) =
                plain.merges().iter().find_map(|merged| Some((self.ground.merged(merged)?, merged)))?;
            Some(match self.ground.owned(merged) {
                Some(repository) => Verdict::Merging(pull, repository),
                None => Verdict::Denied(Denial::Unowned { pull }),
            })
        };
        refused.map_or_else(|| merging().unwrap_or(Verdict::Passed), Verdict::Denied)
    }

    fn escaped(&self, bounds: &Bounds, named: &[Target]) -> Option<Denial> {
        let worktree = || bounds.made(|place| self.ground.rendered(place));
        named.iter().find_map(|written| match self.expanded(written) {
            Some(given) => {
                let absolute = given.absolute()?.normalised();
                bounds
                    .outside(&absolute)
                    .map(|outside| Denial::Outside { path: self.ground.rendered(outside), worktree: worktree() })
            }
            None => Some(Denial::Unbounded { written: Written(written.text().to_owned()), worktree: worktree() }),
        })
    }

    fn refusal(&self, edited: &Edited) -> Option<Denial> {
        edited.made(|edit, directory| {
            let unresolved = |written: &Target| Denial::Unresolved { written: Written(written.text().to_owned()) };
            match edit {
                Edit::InPlace(editor) => Some(Denial::InPlace(Line::new(editor.to_string()))),
                Edit::Wrote(written) => match self.resolved(written, directory) {
                    Some(path) => {
                        self.repository(&path).map(|repository| Denial::Wrote(self.placed(&path, &repository)))
                    }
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
        })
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

impl Denial {
    fn shown(&self) -> Shown {
        Encoded::told(&Shown::said(<&'static str>::from(self)), [self])
    }
}
