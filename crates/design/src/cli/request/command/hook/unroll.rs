mod rerun;

use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use console_ports::Shown;
use invariants::Ignoring;
use json_ports::{JsonFailure, Raw};
use newtype::{Newtype, Wrapping};
use newtype_derive::{Newtype, Serialize};

use file_ports::{Kind, Location, Root};
use gh_ports::{PullNumber, Repository};
use grammar::shell::{Act, Directory, Edit, Reach, Target};
use machine::{Edge, Ended, Stat, State};
use machine_derive::{Asking, Next};

use super::super::Ground;
use super::reply::Reply;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Encoded, Line, Locals, ShellLine};
use crate::{HookEvent, Outcome};
use rerun::{Heading, Merge};

#[derive(Debug, serde::Deserialize)]
#[serde(try_from = "Arrived")]
pub struct Running {
    cwd: Location,
    input: Input,
}

#[derive(Debug, serde::Deserialize)]
struct Arrived {
    #[serde(default)]
    cwd: Location,
    tool_name: Named,
    tool_input: Raw,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
enum Named {
    Bash,
}

#[derive(Debug, Default, serde::Deserialize)]
struct Input {
    #[serde(default)]
    command: Option<ShellLine>,
}

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq)]
struct Written(String);

#[derive(strum::Display, strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
enum Spawner {
    Claude,
}

#[derive(json_derive::Ours, serde::Serialize, strum::IntoStaticStr, Clone, Debug, PartialEq, Eq)]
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
    #[strum(serialize = "Refused: the program below starts a session of its own, and a session runs under a \
                         wall-time cap it is given at spawn. Spawn it through design: design session --for <span \
                         such as 1h30m> --brief <file appended to the system prompt> <what to do>.")]
    Unspawned(Line),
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
    #[strum(serialize = "Refused: the merge of the pull request below names no repository it can read, so the gate \
                         cannot tell whose pull request it would check. Name it: gh pr merge <number> -R \
                         <owner>/<name>.")]
    Unowned { pull: PullNumber },
}

#[derive(json_derive::Ours, serde::Serialize, Clone, Debug, PartialEq, Eq)]
struct Placed {
    path: Location,
    repository: Location,
}

#[derive(Debug)]
struct Judging<'ground> {
    ground: &'ground Ground,
    cwd: Root,
    repositories: Repositories,
}

#[derive(Debug, Default)]
struct Repositories(BTreeMap<Location, Kind>);

#[derive(Debug)]
enum Verdict {
    Denied(Denial),
    Passed,
    Merging(PullNumber, Repository),
}

#[derive(Next, Debug)]
pub enum Probed {
    Ended(Ended<Result<Reply, Failure>>),
    Locating(Locating),
}

impl TryFrom<Arrived> for Running {
    type Error = JsonFailure;

    fn try_from(arrived: Arrived) -> Result<Running, JsonFailure> {
        let Arrived { cwd, tool_name: Named::Bash, tool_input } = arrived;
        Ok(Running { cwd, input: tool_input.decoded()? })
    }
}

impl<'ground> Edge<&'ground Ground> for Running {
    type Next = Probing<'ground>;

    fn take(self, ground: &'ground Ground) -> Probing<'ground> {
        let Running { cwd, input } = self;
        let judging = Judging { ground, cwd: Root::from(ground.resolved(&cwd)), repositories: Repositories::default() };
        let markers = judging.markers(&input);
        Probing { markers: markers.into_iter().map(Stat::new).collect(), input, judging }
    }
}

#[derive(Asking, Debug)]
pub struct Probing<'ground> {
    #[asks]
    markers: Vec<Stat>,
    input: Input,
    judging: Judging<'ground>,
}

#[derive(Asking, Debug)]
pub struct Locating {
    #[asks]
    local: Locals,
    merge: Merge,
}

impl State for Probing<'_> {
    type Next = Probed;

    fn next(self, kinds: Self::Answer) -> Probed {
        let Probing { input, judging, .. } = self;
        let markers = judging.markers(&input);
        let judged = Judging { repositories: Repositories(markers.into_iter().zip(kinds).collect()), ..judging };
        match judged.judged(&input) {
            Verdict::Denied(denial) => Probed::Ended(Ended::new(Ok(Reply::Deny { reason: denial.shown() }))),
            Verdict::Passed => Probed::Ended(Ended::new(Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse))))),
            Verdict::Merging(pull, repository) => {
                let Judging { ground, cwd, .. } = judged;
                let merge = Merge::new(pull, repository, Location::from(&cwd));
                Probed::Locating(Locating { local: ground.locals(), merge })
            }
        }
    }
}

impl State for Locating {
    type Next = Heading;

    fn next(self, local: Self::Answer) -> Heading {
        self.merge.take(local)
    }
}

impl Repositories {
    const MARKER: &'static str = ".git";

    fn markers(path: &Location) -> impl Iterator<Item = Location> {
        path.ancestors().map(|directory| directory.join(Repositories::MARKER))
    }

    fn holding(&self, path: &Location) -> Option<Root> {
        let marked = |directory: &Location| {
            self.0.get(&directory.join(Repositories::MARKER)).is_some_and(|kind| *kind != Kind::Missing)
        };
        path.ancestors().find(marked).map(Root::from)
    }
}

impl Judging<'_> {
    fn unruled(act: &Act) -> Option<Denial> {
        let Act::Unruled(deletion) = act else { return None };
        Some(Denial::Unruled(Line::new(deletion.to_string())))
    }

    fn interpreted(act: &Act) -> Option<Denial> {
        let Act::Interpreted(program) = act else { return None };
        Some(Denial::Interpreted(Line::new(program.to_string())))
    }

    fn spawner(act: &Act) -> Option<Denial> {
        let Act::Ran(ran) = act else { return None };
        let spawned = Spawner::from_str(ran.program()).ignoring(Ignored::Unplain)?;
        Some(Denial::Unspawned(Line::new(spawned.to_string())))
    }

    fn markers(&self, input: &Input) -> BTreeSet<Location> {
        let command = input.command.as_ref().map(Wrapping::inner);
        let read = command.and_then(|line| Act::read(line, Reach::Plain).ignoring(Ignored::Unprobed));
        let written = read.unwrap_or_default().into_iter().flat_map(|act| {
            let Act::Edited { edit, directory } = act else { return Vec::new() };
            let targets = match edit {
                Edit::InPlace(_) => Vec::new(),
                Edit::Wrote(written) => vec![written],
                Edit::Moved { sources, destination } => sources.into_iter().chain([destination]).collect(),
            };
            targets.iter().filter_map(|target| self.resolved(target, &directory)).collect::<Vec<Location>>()
        });
        written.flat_map(|path| Repositories::markers(&path).collect::<Vec<Location>>()).collect()
    }

    fn judged(&self, input: &Input) -> Verdict {
        let line = input.command.clone().unwrap_or_default();
        let command = line.inner().as_str();
        let acts = match Act::read(command, Reach::Plain) {
            Ok(acts) => acts,
            Err(unreadable) => return Verdict::Denied(Denial::Unreadable(Line::new(unreadable.span().to_owned()))),
        };
        let refused = acts
            .iter()
            .find_map(Judging::unruled)
            .or_else(|| acts.iter().find_map(Judging::interpreted))
            .or_else(|| acts.iter().find_map(Judging::spawner))
            .or_else(|| acts.iter().find_map(|act| self.refusal(act)));
        let merging = || acts.iter().find_map(|act| self.merging(act)).unwrap_or(Verdict::Passed);
        refused.map_or_else(merging, Verdict::Denied)
    }

    fn merging(&self, act: &Act) -> Option<Verdict> {
        let Act::Merged(merged) = act else { return None };
        let pull = self.ground.merged(merged)?;
        Some(match self.ground.owned(merged) {
            Some(repository) => Verdict::Merging(pull, repository),
            None => Verdict::Denied(Denial::Unowned { pull }),
        })
    }

    fn refusal(&self, act: &Act) -> Option<Denial> {
        let Act::Edited { edit, directory } = act else { return None };
        let unresolved = |written: &Target| Denial::Unresolved { written: Written(written.text().to_owned()) };
        match edit {
            Edit::InPlace(editor) => Some(Denial::InPlace(Line::new(editor.to_string()))),
            Edit::Wrote(written) => match self.resolved(written, directory) {
                Some(path) => {
                    let holding = self.repositories.holding(&path);
                    holding.map(|repository| Denial::Wrote(self.placed(&path, &repository)))
                }
                None => Some(unresolved(written)),
            },
            Edit::Moved { sources, destination } => {
                let blind = sources
                    .iter()
                    .chain([destination])
                    .find(|written| self.resolved(written, directory).is_none())
                    .map(unresolved);
                let landing = self.resolved(destination, directory).and_then(|path| self.repositories.holding(&path));
                blind.or_else(|| {
                    sources.iter().filter_map(|source| self.resolved(source, directory)).find_map(|path| {
                        let repository =
                            self.repositories.holding(&path).filter(|held| landing.as_ref() != Some(held))?;
                        Some(Denial::Moved(self.placed(&path, &repository)))
                    })
                })
            }
        }
    }

    fn resolved(&self, written: &Target, directory: &Directory) -> Option<Location> {
        let given = self.ground.expanded(written)?;
        let base = given.absolute().cloned();
        let below = base.or_else(|| self.ground.directed(&Location::from(&self.cwd), directory))?;
        Some(below.join(&given).normalized())
    }

    fn placed(&self, path: &Location, repository: &Root) -> Placed {
        Placed { path: self.ground.rendered(path), repository: self.ground.rendered(&Location::from(repository)) }
    }
}

impl Denial {
    fn shown(&self) -> Shown {
        Encoded::told(&Shown::said(<&'static str>::from(self)), [self])
    }
}
