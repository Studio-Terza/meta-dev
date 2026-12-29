use std::{iter, slice};

use pipeline::{Frontier, Measure, Stepping, Walked};

use super::lexeme::Assigning;
use super::reading::Reading;
use super::spelled::{
    Argued, Branching, Flag, Flagged, Gitting, Joined, Merging, Pathed, SedFlag, Skip, Skipping, Speaking, Spelling,
};
use super::{
    Act, Changed, Commands, Deletion, Directory, Edit, Editor, Expanding, Interpreter, Merged, Part, Ran, Reach,
    Simple, Target, Unreadable, Word,
};
use crate::Whole;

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
    ended: Vec<Vec<&'word Word>>,
    run: Option<Vec<&'word Word>>,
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
                Some((target, after)) => going(after, at.changed(Changed::from(Target::of(target, assigned)))),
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
            Some(simple) => match walk.stepped(simple, scope) {
                Ok(walked) => Walked::Going(Walking { walk: walked, rest, scope }),
                Err(unreadable) => Walked::Reached(Err(unreadable)),
            },
        }
    }
}

impl<'word> Stepping for Executing<'word> {
    type Item = &'word Word;

    fn stepped(self, word: &'word Word) -> Executing<'word> {
        let Executing { ended, run } = self;
        match (run, Argued::of(&word.text)) {
            (None, Some(Argued::Exec)) => Executing { ended, run: Some(Vec::new()) },
            (None, _) => Executing { ended, run: None },
            (Some(whole), Some(Argued::Terminator)) => {
                Executing { ended: ended.into_iter().chain([whole]).collect(), run: None }
            }
            (Some(begun), _) => Executing { ended, run: Some(begun.into_iter().chain([word]).collect()) },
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
    acts: Vec<Act>,
}

pipeline::measured! {
    #[derive(Debug)]
    struct Found {
        acts: Vec<Act>,
        changed: Option<Changed>,
    }
}

impl Act {
    pub fn read(command: &str, reach: Reach) -> Result<Vec<Act>, Unreadable> {
        Walk::scanned(command, Scope { depth: Depth::Top, assigned: &[], reach }).map(|walk| walk.acts)
    }

    fn wrote(path: &Word, assigned: &[Assigned]) -> Act {
        Act::from(Edit::Wrote(Target::of(path, assigned)))
    }
}

impl From<Edit> for Act {
    fn from(edit: Edit) -> Act {
        Act::Edited { edit, directory: Directory::Started }
    }
}

impl Directory {
    pub fn after(command: &str, reach: Reach) -> Result<Directory, Unreadable> {
        Walk::scanned(command, Scope { depth: Depth::Top, assigned: &[], reach }).map(|walk| walk.directory)
    }
}

impl Commands {
    fn walked(&self, scope: Scope<'_>) -> Result<Walk, Unreadable> {
        let first = Walk { assigned: scope.assigned.to_vec(), ..Walk::default() };
        pipeline::Walk::walked(Walking { walk: first, rest: self.0.iter(), scope })
    }
}

impl Ran {
    fn of(words: &[&Word], assigned: &[Assigned]) -> Option<Ran> {
        let keyword = |word: &&&Word| Spelling::of(&word.text) == Some(Spelling::Keyword);
        let run: Vec<&&Word> = words.iter().skip_while(keyword).collect();
        let (head, rest) = run.split_first()?;
        let named = Target::of(head, assigned).resolved(|_unassigned| None).unwrap_or_else(|| head.text.clone());
        let program = Pathed::base(&named).unwrap_or(&named).to_owned();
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

    fn joined(self) -> Option<Target> {
        let text = Whole::after::<Joined>(&self.text)?;
        let (first, later) = self.parts.split_first()?;
        let kept = match first {
            Part::Text(written) => Whole::after::<Joined>(written),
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
    fn scanned(command: &str, scope: Scope<'_>) -> Result<Walk, Unreadable> {
        Reading::commands(command, scope.reach)?.walked(scope)
    }

    fn stepped(self, simple: &Simple, outer: Scope<'_>) -> Result<Walk, Unreadable> {
        let Walk { directory: here, assigned, acts } = self;
        let words: Vec<&Word> = simple.words.iter().collect();
        let scope = Scope { assigned: &assigned, ..outer };
        let found = Found::command(&words, scope)?;
        let nested = Scope { depth: Depth::Nested, ..scope };
        let scripts = simple.scripts.iter().map(|script| Ok(script.walked(nested)?.acts));
        let inner = scripts.collect::<Result<Vec<Vec<Act>>, Unreadable>>()?;
        let wrote = simple.written.iter().map(|written| Act::wrote(written, &assigned));
        let spelled = |word: &&&Word| Spelling::of(&word.text) == Some(Spelling::Assignment);
        let arguments = words.iter().skip_while(spelled).skip(1).copied().chain(&simple.written);
        let rooted = arguments.filter_map(Word::rooted).map(|word| Act::Named(Target::of(word, &assigned)));
        let ran = Ran::of(&Found::unassigned(&words), &assigned).map(Act::Ran);
        let own = wrote.chain(rooted).chain(ran).chain(found.acts);
        let placed = own.chain(inner.into_iter().flatten()).map(|act| act.beneath(&here));
        let done = acts.into_iter().chain(placed).collect();
        let recorded = Assigned::recorded(&words, &assigned);
        let directory = match found.changed {
            Some(changed) => here.changed(changed),
            None => here,
        };
        Ok(Walk { directory, assigned: assigned.into_iter().chain(recorded).collect(), acts: done })
    }
}

impl Word {
    fn rooted(&self) -> Option<&Word> {
        let variable = matches!(self.parts.first(), Some(Part::Variable(_)));
        let rooted = matches!(self.text.chars().next(), Some('/' | '~'));
        (variable || rooted).then_some(self)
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
        let Assigning::Name(name) = Whole::opening(text)?;
        let written = Whole::after::<Assigning<'_>>(text)?;
        let head = Some(written).filter(|value| !value.is_empty()).map(|value| Part::Text(value.to_owned()));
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
                    let pushed = Found::pushed(commanded.as_ref());
                    let branched = Found::branched(commanded.as_ref(), scope.assigned);
                    let acted = Found::acted(pushed.into_iter().chain(branched));
                    Ok(acted.joined(Found::deleted(Deletion::GitClean, arguments, depth)))
                }
                Some(Spelling::Find) => {
                    let deleting = arguments.iter().any(|word| Argued::of(&word.text) == Some(Argued::Delete));
                    let deleted = if deleting {
                        Found::deleted(Deletion::FindDelete, arguments, depth)
                    } else {
                        Found::default()
                    };
                    let executing = pipeline::Walk::stepped(Executing::default(), arguments.iter().copied());
                    let nested = Scope { depth: Depth::Nested, ..scope };
                    let commands = executing.ended.into_iter().chain(executing.run);
                    let executed = commands.map(|command| Found::command(&command, nested));
                    let runs = executed.collect::<Result<Vec<Found>, Unreadable>>()?;
                    Ok(deleted.joined(Found::total(runs)))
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
                    Ok(Found::acted(Found::paths(arguments).map(|path| Act::wrote(path, scope.assigned))))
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
                    Ok(Found::acted(moved.map(Act::from)))
                }
                Some(Spelling::Cd) => {
                    let target = Found::paths(arguments).next().map(|word| Target::of(word, scope.assigned));
                    Ok(Found { changed: Some(target.map_or(Changed::Unknown, Changed::from)), ..Found::default() })
                }
                Some(Spelling::Gh) => Ok(match arguments {
                    [pr, merge, rest @ ..]
                        if Merging::of(&pr.text) == Some(Merging::Pr)
                            && Merging::of(&merge.text) == Some(Merging::Merge) =>
                    {
                        let pull = Found::positional::<Merging>(rest).map(|word| Target::of(word, scope.assigned));
                        let repository = Found::repository(rest, scope.assigned);
                        Found::acted([Act::Merged(Merged { pull, repository })])
                    }
                    [] | [_] | [_, _, ..] => Found::default(),
                }),
                Some(Spelling::Keyword | Spelling::Assignment | Spelling::Export | Spelling::Xargs) => {
                    Ok(Found::default())
                }
                None => Ok(Found::acted(Interpreter::of(&head.text).map(Act::Interpreted))),
            },
            None => Ok(Found::default()),
        }
    }

    fn unassigned<'word>(run: &[&'word Word]) -> Vec<&'word Word> {
        run.iter().copied().skip_while(|word| Spelling::of(&word.text) == Some(Spelling::Assignment)).collect()
    }

    fn acted(acts: impl IntoIterator<Item = Act>) -> Found {
        Found { acts: acts.into_iter().collect(), changed: None }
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
        Found::acted(unruled.map(Act::Unruled))
    }

    fn scripted(script: &str, scope: Scope<'_>) -> Result<Found, Unreadable> {
        let walk = Walk::scanned(script, Scope { depth: Depth::Nested, ..scope })?;
        Ok(Found::acted(walk.acts.into_iter().filter(|act| !matches!(act, Act::Ran(_)))))
    }

    fn repository(arguments: &[&Word], assigned: &[Assigned]) -> Option<Target> {
        let spaced = arguments.iter().zip(arguments.iter().skip(1)).find_map(|(flag, value)| {
            (Merging::of(&flag.text) == Some(Merging::Repository)).then(|| Target::of(value, assigned))
        });
        spaced.or_else(|| arguments.iter().find_map(|word| Target::of(word, assigned).joined()))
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
        pipeline::Walk::walked(Pushing { remaining: arguments, at: Directory::Started, assigned })
    }

    fn pushed(commanded: Option<&Commanded<'_, '_>>) -> Option<Act> {
        let pushing = commanded.filter(|git| Gitting::of(&git.verb.text) == Some(Gitting::Push))?;
        Some(Act::Pushed { directory: pushing.at.clone() })
    }

    fn branched(commanded: Option<&Commanded<'_, '_>>, assigned: &[Assigned]) -> Option<Act> {
        let git = commanded?;
        let named = git.rest.iter().zip(git.rest.iter().skip(1)).find_map(|(flag, branch)| {
            (Branching::of(&flag.text) == Some(Branching::Named)).then(|| branch.text.clone())
        })?;
        match Branching::of(&git.verb.text) {
            Some(Branching::Switch) => Some(Act::Branched { directory: git.at.clone(), branch: named }),
            Some(Branching::Worktree) => {
                let (add, options) = git.rest.split_first()?;
                let adding = Branching::of(&add.text) == Some(Branching::Add);
                let path = adding.then(|| Found::positional::<Branching>(options)).flatten()?;
                let directory = git.at.clone().changed(Changed::To(Target::of(path, assigned)));
                Some(Act::Branched { directory, branch: named })
            }
            Some(Branching::Add | Branching::Named | Branching::Valued | Branching::Flag) | None => None,
        }
    }

    fn edited(arguments: &[&Word]) -> Found {
        let in_place = arguments.iter().any(|word| SedFlag::of(&word.text) == Some(SedFlag::InPlace));
        Found::acted(in_place.then_some(Act::from(Edit::InPlace(Editor::Sed))))
    }

    fn paths<'words, 'word>(
        arguments: &'words [&'word Word],
    ) -> impl Iterator<Item = &'word Word> + use<'words, 'word> {
        arguments.iter().copied().filter(|word| Flag::of(&word.text).is_none())
    }
}
