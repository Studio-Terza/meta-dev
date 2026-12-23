use std::{iter, slice};

use pipeline::{Frontier, Stepping, Walk as Stepped, Walked};

use super::lexeme::Assigning;
use super::reading::Reading;
use super::spelled::{
    Argued, Branching, Flag, Flagged, Gitting, Joined, Merging, Pathed, SedFlag, Skip, Skipping, Speaking, Spelling,
};
use super::{
    Branched, Changed, Deletion, Directory, Edit, Edited, Editor, Expanding, Interpreter, Merged, Part, Plain, Pushed,
    Ran, Reach, Simple, Target, Unreadable, Word,
};
use crate::{Prefixed, Whole};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Depth {
    Top,
    Nested,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Assigned {
    name: String,
    parts: Vec<Part>,
}

#[derive(Debug)]
struct Pushing<'words, 'word, 'walk> {
    remaining: &'words [&'word Word],
    at: Directory,
    assigned: &'walk [Assigned],
}

#[derive(Debug)]
struct Walking<'simples, 'walk> {
    walk: Walk,
    rest: slice::Iter<'simples, Simple>,
    scope: Scope<'walk>,
}

#[derive(Debug, Default)]
struct Executing<'word> {
    runs: Vec<Vec<&'word Word>>,
    open: Option<Vec<&'word Word>>,
}

#[derive(Debug)]
struct Commanded<'words, 'word> {
    at: Directory,
    verb: &'word Word,
    rest: &'words [&'word Word],
}

impl<'words, 'word, 'walk> Frontier for Pushing<'words, 'word, 'walk> {
    type Reached = Option<Commanded<'words, 'word>>;

    fn stepped(self) -> Walked<Pushing<'words, 'word, 'walk>, Option<Commanded<'words, 'word>>> {
        let Pushing { remaining, at, assigned } = self;
        let Some((first, rest)) = remaining.split_first() else { return Walked::Reached(None) };
        let going = |left, place| Walked::Going(Pushing { remaining: left, at: place, assigned });
        match Gitting::of(&first.text) {
            None | Some(Gitting::Push) => Walked::Reached(Some(Commanded { at, verb: first, rest })),
            Some(Gitting::Directed) => match rest.split_first() {
                None => Walked::Reached(None),
                Some((target, after)) => {
                    let step = Target::of(target, assigned);
                    let changed = match step.opaque() {
                        Some(_opaque) => Changed::Unknown,
                        None => Changed::To(step),
                    };
                    going(after, at.changed(changed))
                }
            },
            Some(Gitting::Valued) => going(rest.get(1..).unwrap_or_default(), at),
            Some(Gitting::Flag) => going(rest, at),
        }
    }
}

impl Frontier for Walking<'_, '_> {
    type Reached = Result<Walk, Unreadable>;

    fn stepped(self) -> Walked<Self, Result<Walk, Unreadable>> {
        let Walking { walk, mut rest, scope } = self;
        match rest.next() {
            None => Walked::Reached(Ok(walk)),
            Some(simple) => match walk.read(simple, scope) {
                Ok(step) => Walked::Going(Walking { walk: walk.joined(step), rest, scope }),
                Err(unreadable) => Walked::Reached(Err(unreadable)),
            },
        }
    }
}

impl<'word> Stepping for Executing<'word> {
    type Item = &'word Word;

    fn stepped(self, word: &'word Word) -> Executing<'word> {
        let Executing { runs, open } = self;
        match (open, Argued::of(&word.text)) {
            (None, Some(Argued::Exec)) => Executing { runs, open: Some(Vec::new()) },
            (None, _) => Executing { runs, open: None },
            (Some(run), Some(Argued::Terminator)) => {
                Executing { runs: runs.into_iter().chain([run]).collect(), open: None }
            }
            (Some(run), _) => Executing { runs, open: Some(run.into_iter().chain([word]).collect()) },
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Scope<'walk> {
    depth: Depth,
    assigned: &'walk [Assigned],
    reach: Reach,
}

#[derive(Debug, Default)]
struct Walk {
    directory: Directory,
    assigned: Vec<Assigned>,
    unruled: Vec<Deletion>,
    interpreted: Vec<Interpreter>,
    edits: Vec<Edited>,
    merges: Vec<Merged>,
    pushes: Vec<Pushed>,
    branched: Vec<Branched>,
    named: Vec<Target>,
    ran: Vec<Ran>,
}

#[derive(Debug, Default)]
struct Found {
    unruled: Vec<Deletion>,
    interpreted: Vec<Interpreter>,
    edits: Vec<Edit>,
    scripted: Vec<Edited>,
    merges: Vec<Merged>,
    pushes: Vec<Pushed>,
    branched: Vec<Branched>,
    named: Vec<Target>,
    changed: Option<Changed>,
}

impl Plain {
    pub fn read(command: &str, reach: Reach) -> Result<Plain, Unreadable> {
        Plain::scanned(command, Scope { depth: Depth::Top, assigned: &[], reach })
    }

    fn scanned(command: &str, scope: Scope<'_>) -> Result<Plain, Unreadable> {
        Plain::walked(&Reading::simples(command, scope.reach)?, scope)
    }

    fn walked(simples: &[Simple], scope: Scope<'_>) -> Result<Plain, Unreadable> {
        let first = Walk { assigned: scope.assigned.to_vec(), ..Walk::default() };
        let walked = Stepped::walked(Walking { walk: first, rest: simples.iter(), scope })?;
        Ok(Plain {
            unruled: walked.unruled,
            interpreted: walked.interpreted,
            edits: walked.edits,
            merges: walked.merges,
            pushes: walked.pushes,
            branched: walked.branched,
            named: walked.named,
            ran: walked.ran,
            ended: walked.directory,
        })
    }
}

impl Ran {
    fn of(words: &[&Word], assigned: &[Assigned]) -> Option<Ran> {
        let keyword = |word: &&&Word| Spelling::of(&word.text) == Some(Spelling::Keyword);
        let run: Vec<&&Word> = words.iter().skip_while(keyword).collect();
        let (head, rest) = run.split_first()?;
        let named = Target::of(head, assigned).resolved(|_unassigned| None).unwrap_or_else(|| head.text.clone());
        let program = match Pathed::last(&named) {
            Some(Pathed::Base(base)) => base.to_owned(),
            Some(Pathed::Directory) | None => named,
        };
        let arguments: Vec<&Word> = rest.iter().map(|word| **word).collect();
        let spoken = Found::unflagged::<Speaking>(&arguments)
            .iter()
            .filter(|word| Flag::of(&word.text).is_none())
            .take(2)
            .map(|word| word.text.clone())
            .collect();
        Some(Ran { program, spoken })
    }
}

impl Target {
    fn of(word: &Word, assigned: &[Assigned]) -> Target {
        let parts = word.parts.iter().flat_map(|part| Part::substituted(part, assigned)).collect();
        Target { text: word.text.clone(), parts }
    }

    fn joined(word: &Word, assigned: &[Assigned]) -> Option<Target> {
        let whole = Target::of(word, assigned);
        let Prefixed { token: Joined::Repository, rest: text } = Whole::prefixed(&whole.text)?;
        let (first, later) = whole.parts.split_first()?;
        let kept = match first {
            Part::Text(written) => Whole::prefixed(written).map(|Prefixed { token: Joined::Repository, rest }| rest),
            Part::Variable(_) | Part::Opaque => None,
        }?;
        let parts = iter::once(Part::Text(kept.to_owned())).chain(later.iter().cloned()).collect();
        Some(Target { text: text.to_owned(), parts })
    }
}

impl Part {
    fn substituted(part: &Part, assigned: &[Assigned]) -> Vec<Part> {
        match part {
            Part::Variable(name) => assigned
                .iter()
                .rev()
                .find(|earlier| earlier.name == *name)
                .map_or_else(|| vec![part.clone()], |earlier| earlier.parts.clone()),
            Part::Text(_) | Part::Opaque => vec![part.clone()],
        }
    }
}

impl Walk {
    fn joined(self, step: Walk) -> Walk {
        Walk {
            directory: step.directory,
            assigned: self.assigned.into_iter().chain(step.assigned).collect(),
            unruled: self.unruled.into_iter().chain(step.unruled).collect(),
            interpreted: self.interpreted.into_iter().chain(step.interpreted).collect(),
            edits: self.edits.into_iter().chain(step.edits).collect(),
            merges: self.merges.into_iter().chain(step.merges).collect(),
            pushes: self.pushes.into_iter().chain(step.pushes).collect(),
            branched: self.branched.into_iter().chain(step.branched).collect(),
            named: self.named.into_iter().chain(step.named).collect(),
            ran: self.ran.into_iter().chain(step.ran).collect(),
        }
    }

    fn read(&self, simple: &Simple, outer: Scope<'_>) -> Result<Walk, Unreadable> {
        let words: Vec<&Word> = simple.words.iter().collect();
        let scope = Scope { assigned: &self.assigned, ..outer };
        let found = Found::command(&words, scope)?;
        let nested = Scope { depth: Depth::Nested, ..scope };
        let scripts =
            simple.scripts.iter().map(|script| Plain::walked(script, nested)).collect::<Result<Vec<_>, _>>()?;
        let here = &self.directory;
        let wrote = simple.written.iter().map(|written| Edit::Wrote(Target::of(written, &self.assigned)));
        let local = wrote.chain(found.edits).map(|edit| Edited { edit, directory: here.clone() });
        let inner_edits = scripts.iter().flat_map(|plain| plain.edits.iter().cloned());
        let scripted = found.scripted.into_iter().chain(inner_edits).map(|edited| edited.beneath(here));
        let inner_unruled = scripts.iter().flat_map(|plain| plain.unruled.iter().copied());
        let inner_interpreted = scripts.iter().flat_map(|plain| plain.interpreted.iter().copied());
        let inner_merges = scripts.iter().flat_map(|plain| plain.merges.iter().cloned());
        let inner_pushes = scripts.iter().flat_map(|plain| plain.pushes.iter().cloned());
        let pushed = found.pushes.into_iter().chain(inner_pushes).map(|pushes| pushes.beneath(here));
        let inner_branched = scripts.iter().flat_map(|plain| plain.branched.iter().cloned());
        let branched = found.branched.into_iter().chain(inner_branched).map(|made| made.beneath(here));
        let spelled = |word: &&&Word| Spelling::of(&word.text) == Some(Spelling::Assignment);
        let arguments = words.iter().skip_while(spelled).skip(1).copied().chain(&simple.written);
        let rooted = arguments
            .filter(|word| Word::placing(word) == Placing::Rooted)
            .map(|word| Target::of(word, &self.assigned));
        let inner_named = scripts.iter().flat_map(|plain| plain.named.iter().cloned());
        let next = found.changed.map_or_else(|| here.clone(), |changed| here.clone().changed(changed));
        let assigned = Assigned::recorded(&words, &self.assigned);
        let ran = Ran::of(&Found::unassigned(&words), &self.assigned);
        let inner_ran = scripts.iter().flat_map(|plain| plain.ran.iter().cloned());
        Ok(Walk {
            directory: next,
            ran: ran.into_iter().chain(inner_ran).collect(),
            unruled: found.unruled.into_iter().chain(inner_unruled).collect(),
            interpreted: found.interpreted.into_iter().chain(inner_interpreted).collect(),
            merges: found.merges.into_iter().chain(inner_merges).collect(),
            pushes: pushed.collect(),
            branched: branched.collect(),
            named: rooted.chain(found.named).chain(inner_named).collect(),
            edits: local.chain(scripted).collect(),
            assigned,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placing {
    Rooted,
    Loose,
}

impl Word {
    fn placing(&self) -> Placing {
        let variable = matches!(self.parts.first(), Some(Part::Variable(_)));
        let rooted = matches!(self.text.chars().next(), Some('/' | '~'));
        if variable || rooted { Placing::Rooted } else { Placing::Loose }
    }
}

impl Assigned {
    fn recorded(words: &[&Word], earlier: &[Assigned]) -> Vec<Assigned> {
        let spelled = |word: &&&Word| Spelling::of(&word.text);
        let exported = words.first().and_then(|first| spelled(&first)) == Some(Spelling::Export);
        let assignments: Vec<&Word> = words.iter().copied().skip(usize::from(exported)).collect();
        let only = assignments.iter().all(|word| spelled(&word) == Some(Spelling::Assignment));
        let read = assignments.iter().filter_map(|word| Assigned::read(word, earlier));
        if only { read.collect() } else { Vec::new() }
    }

    fn read(word: &Word, earlier: &[Assigned]) -> Option<Assigned> {
        let (first, rest) = word.parts.split_first()?;
        let text = match first {
            Part::Text(text) => Some(text),
            Part::Variable(_) | Part::Opaque => None,
        }?;
        let prefixed: Prefixed<'_, Assigning<'_>> = Whole::prefixed(text)?;
        let Assigning::Name(name) = prefixed.token;
        let head = Some(prefixed.rest).filter(|value| !value.is_empty()).map(|value| Part::Text(value.to_owned()));
        let value = head.into_iter().chain(rest.iter().cloned());
        let parts = value.flat_map(|part| Part::substituted(&part, earlier)).collect();
        Some(Assigned { name: name.to_owned(), parts })
    }
}

impl Found {
    fn command(words: &[&Word], scope: Scope<'_>) -> Result<Found, Unreadable> {
        let spelled = |word: &&Word| Spelling::of(&word.text);
        let unwrapped = iter::successors(Some((Found::unassigned(words), scope.depth)), |(run, _depth)| {
            let (head, arguments) = run.split_first()?;
            let xargs = spelled(head) == Some(Spelling::Xargs);
            xargs.then(|| (Found::unassigned(Found::unflagged::<Argued>(arguments)), Depth::Nested))
        });
        let (run, depth) = unwrapped.last().unwrap_or_else(|| (Vec::new(), scope.depth));
        match run.split_first() {
            Some((head, arguments)) => match spelled(head) {
                Some(Spelling::Rm) => Ok(Found::deleted(Deletion::Rm, arguments, depth)),
                Some(Spelling::Rmdir) => Ok(Found::deleted(Deletion::Rmdir, arguments, depth)),
                Some(Spelling::Cargo) => Ok(Found::deleted(Deletion::CargoClean, arguments, depth)),
                Some(Spelling::Git) => {
                    let commanded = Found::commanded(arguments, scope.assigned);
                    let pushes = Found::pushed(commanded.as_ref()).into_iter().collect();
                    let branched = Found::branched(commanded.as_ref(), scope.assigned).into_iter().collect();
                    Ok(Found { pushes, branched, ..Found::deleted(Deletion::GitClean, arguments, depth) })
                }
                Some(Spelling::Find) => {
                    let deleting = arguments.iter().any(|word| Argued::of(&word.text) == Some(Argued::Delete));
                    let deleted = if deleting {
                        Found::deleted(Deletion::FindDelete, arguments, depth)
                    } else {
                        Found::default()
                    };
                    let nested = Scope { depth: Depth::Nested, ..scope };
                    let Executing { runs, open } = Stepped::stepped(Executing::default(), arguments.iter().copied());
                    let found = runs.iter().chain(&open).map(|executing| Found::command(executing, nested));
                    let executed = found.collect::<Result<Vec<Found>, Unreadable>>()?;
                    Ok(iter::once(deleted).chain(executed).reduce(Found::joined).unwrap_or_default())
                }
                Some(Spelling::Shell) => {
                    let optional = |word: &&Word| {
                        matches!(
                            Argued::of(&word.text),
                            Some(Argued::Flag | Argued::Valued | Argued::Exec | Argued::Delete)
                        )
                    };
                    let start = arguments.iter().position(|word| !optional(word)).unwrap_or(arguments.len());
                    match arguments.get(start..).unwrap_or_default() {
                        [first, script, ..] if Argued::of(&first.text) == Some(Argued::Script) => {
                            Found::scripted(&script.text, scope)
                        }
                        [..] => Ok(Found::default()),
                    }
                }
                Some(Spelling::Sed) => Ok(Found::edited(arguments)),
                Some(Spelling::Tee) => {
                    let edits =
                        Found::paths(arguments).map(|path| Edit::Wrote(Target::of(path, scope.assigned))).collect();
                    Ok(Found { edits, ..Found::default() })
                }
                Some(Spelling::Mv) => {
                    let paths: Vec<Target> =
                        Found::paths(arguments).map(|word| Target::of(word, scope.assigned)).collect();
                    let moved = paths.split_last().filter(|(_destination, sources)| !sources.is_empty()).map(
                        |(destination, sources)| Edit::Moved {
                            sources: sources.to_vec(),
                            destination: destination.clone(),
                        },
                    );
                    Ok(Found { edits: moved.into_iter().collect(), ..Found::default() })
                }
                Some(Spelling::Cd) => {
                    let target = Found::paths(arguments).next().map(|word| Target::of(word, scope.assigned));
                    let changed = target.map_or(Changed::Unknown, |step| match step.opaque() {
                        Some(_opaque) => Changed::Unknown,
                        None => Changed::To(step),
                    });
                    Ok(Found { changed: Some(changed), ..Found::default() })
                }
                Some(Spelling::Gh) => Ok(match arguments {
                    [pr, merge, rest @ ..]
                        if Merging::of(&pr.text) == Some(Merging::Pr)
                            && Merging::of(&merge.text) == Some(Merging::Merge) =>
                    {
                        let pull = Found::positional::<Merging>(rest).map(|word| Target::of(word, scope.assigned));
                        let repository = Found::repository(rest, scope.assigned);
                        Found { merges: vec![Merged { pull, repository }], ..Found::default() }
                    }
                    [] | [_] | [_, _, ..] => Found::default(),
                }),
                Some(Spelling::Keyword | Spelling::Assignment | Spelling::Export | Spelling::Xargs) => {
                    Ok(Found::default())
                }
                None => {
                    let interpreted = Interpreter::of(&head.text).into_iter().collect();
                    Ok(Found { interpreted, ..Found::default() })
                }
            },
            None => Ok(Found::default()),
        }
    }

    fn unassigned<'word>(run: &[&'word Word]) -> Vec<&'word Word> {
        run.iter().copied().skip_while(|word| Spelling::of(&word.text) == Some(Spelling::Assignment)).collect()
    }

    fn joined(self, other: Found) -> Found {
        Found {
            unruled: self.unruled.into_iter().chain(other.unruled).collect(),
            interpreted: self.interpreted.into_iter().chain(other.interpreted).collect(),
            edits: self.edits.into_iter().chain(other.edits).collect(),
            scripted: self.scripted.into_iter().chain(other.scripted).collect(),
            merges: self.merges.into_iter().chain(other.merges).collect(),
            pushes: self.pushes.into_iter().chain(other.pushes).collect(),
            branched: self.branched.into_iter().chain(other.branched).collect(),
            named: self.named.into_iter().chain(other.named).collect(),
            changed: other.changed.or(self.changed),
        }
    }

    fn deleted(deletion: Deletion, arguments: &[&Word], depth: Depth) -> Found {
        let sub = arguments
            .iter()
            .find(|word| !matches!(Argued::of(&word.text), Some(Argued::Flag | Argued::Script | Argued::Valued)));
        let cleaning = sub.and_then(|word| Argued::of(&word.text)) == Some(Argued::Clean);
        let deleting = match deletion {
            Deletion::CargoClean | Deletion::GitClean => cleaning,
            Deletion::Rm | Deletion::Rmdir | Deletion::FindDelete => true,
        };
        let expanded = arguments.iter().any(|word| word.expanding == Expanding::Expanded);
        let unruled = (deleting && (depth == Depth::Nested || expanded)).then_some(deletion);
        Found { unruled: unruled.into_iter().collect(), ..Found::default() }
    }

    fn scripted(script: &str, scope: Scope<'_>) -> Result<Found, Unreadable> {
        let plain = Plain::scanned(script, Scope { depth: Depth::Nested, ..scope })?;
        Ok(Found {
            unruled: plain.unruled,
            interpreted: plain.interpreted,
            scripted: plain.edits,
            merges: plain.merges,
            pushes: plain.pushes,
            branched: plain.branched,
            named: plain.named,
            ..Found::default()
        })
    }

    fn repository(arguments: &[&Word], assigned: &[Assigned]) -> Option<Target> {
        let spaced = arguments.iter().zip(arguments.iter().skip(1)).find_map(|(flag, value)| {
            (Merging::of(&flag.text) == Some(Merging::Repository)).then(|| Target::of(value, assigned))
        });
        spaced.or_else(|| arguments.iter().find_map(|word| Target::joined(word, assigned)))
    }

    fn positional<'word, Spelled: Skipping>(arguments: &[&'word Word]) -> Option<&'word Word> {
        Found::unflagged::<Spelled>(arguments).first().copied()
    }

    fn unflagged<'words, 'word, Spelled: Skipping>(arguments: &'words [&'word Word]) -> &'words [&'word Word] {
        let skipped = iter::successors(Some(arguments), |remaining| {
            let (first, rest) = remaining.split_first()?;
            match Spelled::skip(&first.text)? {
                Skip::Valued => Some(rest.get(1..).unwrap_or_default()),
                Skip::Flag => Some(rest),
            }
        });
        skipped.last().unwrap_or(arguments)
    }

    fn commanded<'words, 'word>(
        arguments: &'words [&'word Word],
        assigned: &[Assigned],
    ) -> Option<Commanded<'words, 'word>> {
        Stepped::walked(Pushing { remaining: arguments, at: Directory::Started, assigned })
    }

    fn pushed(commanded: Option<&Commanded<'_, '_>>) -> Option<Pushed> {
        let pushing = commanded.filter(|git| Gitting::of(&git.verb.text) == Some(Gitting::Push))?;
        Some(Pushed { directory: pushing.at.clone() })
    }

    fn branched(commanded: Option<&Commanded<'_, '_>>, assigned: &[Assigned]) -> Option<Branched> {
        let git = commanded?;
        let named = git.rest.iter().zip(git.rest.iter().skip(1)).find_map(|(flag, branch)| {
            (Branching::of(&flag.text) == Some(Branching::Named)).then(|| branch.text.clone())
        })?;
        match Branching::of(&git.verb.text) {
            Some(Branching::Switch) => Some(Branched { directory: git.at.clone(), branch: named }),
            Some(Branching::Worktree) => {
                let (add, options) = git.rest.split_first()?;
                let adding = Branching::of(&add.text) == Some(Branching::Add);
                let path = adding.then(|| Found::positional::<Branching>(options)).flatten()?;
                let directory = git.at.clone().changed(Changed::To(Target::of(path, assigned)));
                Some(Branched { directory, branch: named })
            }
            Some(Branching::Add | Branching::Named | Branching::Valued | Branching::Flag) | None => None,
        }
    }

    fn edited(arguments: &[&Word]) -> Found {
        let in_place = arguments.iter().any(|word| SedFlag::of(&word.text) == Some(SedFlag::InPlace));
        let edits = in_place.then_some(Edit::InPlace(Editor::Sed)).into_iter().collect();
        Found { edits, ..Found::default() }
    }

    fn paths<'words, 'word>(
        arguments: &'words [&'word Word],
    ) -> impl Iterator<Item = &'word Word> + use<'words, 'word> {
        arguments.iter().copied().filter(|word| Flag::of(&word.text).is_none())
    }
}
