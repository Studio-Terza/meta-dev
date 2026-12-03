use std::iter;

use pipeline::{Frontier, Walked};

use super::lexeme::Assigning;
use super::reading::Reading;
use super::spelled::{Argued, Flag, Gitting, Merging, Pathed, SedFlag, Spelling};
use super::{
    Changed, Deletion, Directory, Edit, Edited, Editor, Expanding, Interpreter, Merged, Part, Plain, Pushed, Ran,
    Simple, Target, Unreadable, Word,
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

impl<'words, 'word, 'walk> Frontier for Pushing<'words, 'word, 'walk> {
    type Reached = Option<Pushed>;

    fn stepped(self) -> Walked<Pushing<'words, 'word, 'walk>, Option<Pushed>> {
        let Pushing { remaining, at, assigned } = self;
        let Some((first, rest)) = remaining.split_first() else { return Walked::Reached(None) };
        let going = |left, place| Walked::Going(Pushing { remaining: left, at: place, assigned });
        match Gitting::of(&first.text) {
            None => Walked::Reached(None),
            Some(Gitting::Push) => Walked::Reached(Some(Pushed { directory: at })),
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

#[derive(Clone, Copy, Debug)]
struct Scope<'walk> {
    depth: Depth,
    assigned: &'walk [Assigned],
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
    named: Vec<Target>,
    changed: Option<Changed>,
}

#[derive(Debug, Default)]
struct Exec<'words> {
    found: Found,
    run: Option<Vec<&'words Word>>,
}

impl Plain {
    pub fn read(command: &str) -> Result<Plain, Unreadable> {
        let scope = Scope { depth: Depth::Top, assigned: &[] };
        Plain::scanned(command, scope)
    }

    fn scanned(command: &str, scope: Scope<'_>) -> Result<Plain, Unreadable> {
        Plain::walked(&Reading::simples(command)?, scope)
    }

    fn walked(simples: &[Simple], scope: Scope<'_>) -> Result<Plain, Unreadable> {
        let first = Walk { assigned: scope.assigned.to_vec(), ..Walk::default() };
        let walked = simples.iter().try_fold(first, |walk, simple| walk.stepped(simple, scope.depth))?;
        Ok(Plain {
            unruled: walked.unruled,
            interpreted: walked.interpreted,
            edits: walked.edits,
            merges: walked.merges,
            pushes: walked.pushes,
            named: walked.named,
            ran: walked.ran,
        })
    }
}

impl Ran {
    fn of(words: &[&Word]) -> Option<Ran> {
        let keyword = |word: &&&Word| Spelling::of(&word.text) == Some(Spelling::Keyword);
        let run: Vec<&&Word> = words.iter().skip_while(keyword).collect();
        let (head, rest) = run.split_first()?;
        let program = Pathed::base(&head.text).unwrap_or(&head.text).to_owned();
        let verb = rest.iter().find(|word| Flag::of(&word.text).is_none()).map(|word| word.text.clone());
        Some(Ran { program, verb })
    }
}

impl Target {
    fn of(word: &Word, assigned: &[Assigned]) -> Target {
        let parts = word.parts.iter().flat_map(|part| Part::substituted(part, assigned)).collect();
        Target { text: word.text.clone(), parts }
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
    fn stepped(self, simple: &Simple, depth: Depth) -> Result<Walk, Unreadable> {
        let words: Vec<&Word> = simple.words.iter().collect();
        let scope = Scope { depth, assigned: &self.assigned };
        let found = Found::command(&words, scope)?;
        let nested = Scope { depth: Depth::Nested, assigned: &self.assigned };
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
        let spelled = |word: &&&Word| Spelling::of(&word.text) == Some(Spelling::Assignment);
        let arguments = words.iter().skip_while(spelled).skip(1).copied().chain(&simple.written);
        let rooted = arguments.filter(|word| Word::rooted(word).is_some()).map(|word| Target::of(word, &self.assigned));
        let inner_named = scripts.iter().flat_map(|plain| plain.named.iter().cloned());
        let next = found.changed.map_or_else(|| here.clone(), |changed| here.clone().changed(changed));
        let assigned = Assigned::recorded(&words, &self.assigned);
        let ran = Ran::of(&Found::unassigned(&words));
        let inner_ran = scripts.iter().flat_map(|plain| plain.ran.iter().cloned());
        Ok(Walk {
            directory: next,
            ran: self.ran.into_iter().chain(ran).chain(inner_ran).collect(),
            unruled: self.unruled.into_iter().chain(found.unruled).chain(inner_unruled).collect(),
            interpreted: self.interpreted.into_iter().chain(found.interpreted).chain(inner_interpreted).collect(),
            merges: self.merges.into_iter().chain(found.merges).chain(inner_merges).collect(),
            pushes: self.pushes.into_iter().chain(pushed).collect(),
            named: self.named.into_iter().chain(rooted).chain(found.named).chain(inner_named).collect(),
            edits: self.edits.into_iter().chain(local).chain(scripted).collect(),
            assigned: self.assigned.iter().cloned().chain(assigned).collect(),
        })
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
            xargs.then(|| (Found::unassigned(Found::utility(arguments)), Depth::Nested))
        });
        let (run, depth) = unwrapped.last().unwrap_or_else(|| (Vec::new(), scope.depth));
        match run.split_first() {
            Some((head, arguments)) => match spelled(head) {
                Some(Spelling::Rm) => Ok(Found::deleted(Deletion::Rm, arguments, depth)),
                Some(Spelling::Rmdir) => Ok(Found::deleted(Deletion::Rmdir, arguments, depth)),
                Some(Spelling::Cargo) => Ok(Found::deleted(Deletion::CargoClean, arguments, depth)),
                Some(Spelling::Git) => {
                    let pushes = Found::pushed(arguments, Directory::Started, scope.assigned).into_iter().collect();
                    Ok(Found { pushes, ..Found::deleted(Deletion::GitClean, arguments, depth) })
                }
                Some(Spelling::Find) => {
                    let deleting = arguments.iter().any(|word| Argued::of(&word.text) == Some(Argued::Delete));
                    let deleted = if deleting {
                        Found::deleted(Deletion::FindDelete, arguments, depth)
                    } else {
                        Found::default()
                    };
                    let first = Exec { found: deleted, run: None };
                    arguments.iter().try_fold(first, |exec, word| exec.read(word, scope))?.ended(scope)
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
                        let pull = Found::positional(rest).map(|word| Target::of(word, scope.assigned));
                        Found { merges: vec![Merged { pull }], ..Found::default() }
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

    fn utility<'words, 'word>(arguments: &'words [&'word Word]) -> &'words [&'word Word] {
        let skipped = iter::successors(Some(arguments), |remaining| {
            let (first, rest) = remaining.split_first()?;
            match Argued::of(&first.text) {
                Some(Argued::Valued) => Some(rest.split_first().map_or(rest, |(_value, after)| after)),
                Some(Argued::Flag | Argued::Script | Argued::Exec | Argued::Delete) => Some(rest),
                Some(Argued::Terminator | Argued::Clean) | None => None,
            }
        });
        skipped.last().unwrap_or(arguments)
    }

    fn scripted(script: &str, scope: Scope<'_>) -> Result<Found, Unreadable> {
        let plain = Plain::scanned(script, Scope { depth: Depth::Nested, ..scope })?;
        Ok(Found {
            unruled: plain.unruled,
            interpreted: plain.interpreted,
            scripted: plain.edits,
            merges: plain.merges,
            pushes: plain.pushes,
            named: plain.named,
            ..Found::default()
        })
    }

    fn positional<'word>(arguments: &[&'word Word]) -> Option<&'word Word> {
        let skipped = iter::successors(Some(arguments), |remaining| {
            let (first, rest) = remaining.split_first()?;
            match Merging::of(&first.text) {
                Some(Merging::Valued) => Some(rest.get(1..).unwrap_or_default()),
                Some(Merging::Flag) => Some(rest),
                Some(Merging::Pr | Merging::Merge) | None => None,
            }
        });
        skipped.last().and_then(|remaining| remaining.first().copied())
    }

    fn pushed(arguments: &[&Word], directory: Directory, assigned: &[Assigned]) -> Option<Pushed> {
        pipeline::Walk::walked(Pushing { remaining: arguments, at: directory, assigned })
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

impl<'words> Exec<'words> {
    fn read(self, word: &'words Word, scope: Scope<'_>) -> Result<Exec<'words>, Unreadable> {
        let argued = Argued::of(&word.text);
        let nested = Scope { depth: Depth::Nested, ..scope };
        match (self.run, argued) {
            (None, Some(Argued::Exec)) => Ok(Exec { found: self.found, run: Some(Vec::new()) }),
            (None, _) => Ok(Exec { found: self.found, run: None }),
            (Some(run), Some(Argued::Terminator)) => {
                let found = self.found.joined(Found::command(&run, nested)?);
                Ok(Exec { found, run: None })
            }
            (Some(run), _) => Ok(Exec { found: self.found, run: Some(run.into_iter().chain([word]).collect()) }),
        }
    }

    fn ended(self, scope: Scope<'_>) -> Result<Found, Unreadable> {
        let nested = Scope { depth: Depth::Nested, ..scope };
        match self.run {
            Some(run) => Ok(self.found.joined(Found::command(&run, nested)?)),
            None => Ok(self.found),
        }
    }
}
