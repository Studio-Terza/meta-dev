mod rerun;

use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use console_ports::Shown;
use invariants::Ignoring;
use json_ports::{JsonFailure, Raw};
use newtype_derive::{Newtype, Serialize};

use file_ports::{Kind, Location, Text};
use gh_ports::{PullNumber, Repository};
use grammar::shell::{Directory, Edit, Edited, Plain, Ran, Reach, Target};
use machine::{Answerer, Driven, Ended, Played, Read, Refusal, Stat, Tape};
use machine_derive::{Driven, State};

use super::super::Ground;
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
    input: Input,
}

#[derive(Debug, serde::Deserialize)]
struct Arrived {
    #[serde(default)]
    cwd: Given,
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
    path: Given,
    repository: Given,
}

#[derive(Debug)]
struct Judging<'ground> {
    ground: &'ground Ground,
    cwd: Place,
    markers: BTreeMap<Place, Kind>,
}

#[derive(Debug)]
enum Verdict {
    Denied(Denial),
    Passed,
    Merging(PullNumber, Repository),
}

#[derive(Driven, Debug)]
enum Probed<'ground> {
    Ended(Ended<Result<Reply, Failure>>),
    Locating(Locating<'ground>),
}

impl TryFrom<Arrived> for Running {
    type Error = JsonFailure;

    fn try_from(arrived: Arrived) -> Result<Running, JsonFailure> {
        let Arrived { cwd, tool_name: Named::Bash, tool_input } = arrived;
        Ok(Running { cwd, input: tool_input.decoded()? })
    }
}

impl Hook for Running {
    fn answered<'hook, A: Answerer>(
        &'hook self,
        ground: &'hook Ground,
        tape: Tape<A>,
    ) -> Played<Result<Reply, Failure>> {
        let judging = Judging { ground, cwd: ground.resolved(&self.cwd), markers: BTreeMap::new() };
        let markers = Judging::plain(&self.input).map_or_default(|plain| judging.markers(&plain));
        let stats = markers.iter().map(|marker| Stat(marker.file())).collect();
        Probing { markers: stats, input: &self.input, judging }.driven(tape)
    }
}

#[derive(State, Debug)]
#[state(Next = Probed<'ground>, by = Judging::probing)]
struct Probing<'ground> {
    #[asks]
    markers: Vec<Stat>,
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
    fn probing(state: Probing<'ground>, kinds: Vec<Kind>) -> Probed<'ground> {
        let Probing { input, judging, .. } = state;
        let markers = Judging::plain(input).map_or_default(|plain| judging.markers(&plain));
        let judged = Judging { markers: markers.into_iter().zip(kinds).collect(), ..judging };
        match judged.judged(input) {
            Verdict::Denied(denial) => Probed::Ended(Ended(Ok(Reply::Deny { reason: denial.shown() }))),
            Verdict::Passed => Probed::Ended(Ended(Ok(Reply::Pass(Outcome::Hooked(HookEvent::PreToolUse))))),
            Verdict::Merging(pull, repository) => {
                let local = Read(judged.ground.kept(Kept::Local).file());
                Probed::Locating(Locating { local, judging: judged, pull, repository })
            }
        }
    }

    fn locating(state: Locating<'ground>, read: Result<Text, Refusal>) -> Gate {
        let Locating { judging, pull, repository, .. } = state;
        let local = Local::heard(read);
        let ground = judging.ground;
        let checkout = local.checkout.map(|given| ground.resolved(&given)).unwrap_or(judging.cwd);
        let specs = local.specs.map(|given| ground.resolved(&given));
        let queue = local.queue.map(|given| ground.resolved(&given));
        let from = ground.rendered(&checkout);
        Gate::begun(checkout.at(|directory| Merging { pull, repository, directory, specs, queue, from }))
    }

    const REPOSITORY: &'static str = ".git";

    fn spawner(ran: &Ran) -> Option<Denial> {
        let spawned = Spawner::from_str(ran.program()).ignoring(Ignored::Unplain)?;
        Some(Denial::Unspawned(Line::new(spawned.to_string())))
    }

    fn plain(input: &Input) -> Option<Plain> {
        input.command.as_ref()?.plain(Reach::Plain).ignoring(Ignored::Unprobed)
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
        let plain = match line.plain(Reach::Plain) {
            Ok(plain) => plain,
            Err(unreadable) => return Verdict::Denied(Denial::Unreadable(Line::new(unreadable.span().to_owned()))),
        };
        let refused = plain
            .unruled()
            .first()
            .map(|deletion| Denial::Unruled(Line::new(deletion.to_string())))
            .or_else(|| plain.interpreted().first().map(|program| Denial::Interpreted(Line::new(program.to_string()))))
            .or_else(|| plain.ran().iter().find_map(Judging::spawner))
            .or_else(|| plain.edits().iter().find_map(|edited| self.refusal(edited)));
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
