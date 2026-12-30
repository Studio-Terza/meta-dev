use std::iter;

use pipeline::{Frontier, Stepping, Walked};

use super::lexeme::Assigning;
use super::reading::Reading;
use super::spelled::{Branching, Dashed, Gitting, Pathed, Skip, Skipping, Speaking, Spelling};
use super::{Act, Assigned, Changed, Commands, Directory, Part, Ran, Reach, Simple, Source, Target, Unreadable, Word};
use crate::Whole;

#[derive(Debug)]
struct Pushing<'words, 'word, 'walk> {
    remaining: &'words [&'word Word],
    at: Directory,
    assigned: &'walk [Assigned],
}

#[derive(Debug)]
struct Commanded<'words, 'word> {
    at: Directory,
    verb: &'word Word,
    rest: &'words [&'word Word],
}

#[derive(Debug, Default)]
struct Walk {
    directory: Directory,
    assigned: Vec<Assigned>,
    acts: Vec<Act>,
    commands: Vec<Vec<Word>>,
}

#[derive(Debug, Default)]
struct Found {
    acts: Vec<Act>,
    changed: Option<Changed>,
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

impl Act {
    pub fn read(command: &str, reach: Reach) -> Result<Vec<Act>, Unreadable> {
        Walk::read(command, reach).map(|walk| walk.acts)
    }
}

impl Directory {
    pub fn after(command: &str, reach: Reach) -> Result<Directory, Unreadable> {
        Walk::read(command, reach).map(|walk| walk.directory)
    }
}

impl Source {
    pub fn commands(&self) -> Result<Vec<Vec<Word>>, Unreadable> {
        Walk::read(&self.0, Reach::Plain).map(|walk| walk.commands)
    }
}

impl Word {
    fn known(self, assigned: &[Assigned]) -> Word {
        let parts = Target::of(&self, assigned).parts;
        Word { parts, ..self }
    }
}

impl Commands {
    fn walked(self, assigned: &[Assigned]) -> Walk {
        let first = Walk { assigned: assigned.to_vec(), ..Walk::default() };
        pipeline::Walk::stepped(first, self.0)
    }
}

impl Ran {
    fn of(words: &[&Word], assigned: &[Assigned]) -> Option<Ran> {
        let keyword = |word: &&&Word| Spelling::of(&word.text) == Some(Spelling::Keyword);
        let run: Vec<&Word> = words.iter().skip_while(keyword).copied().collect();
        let (head, arguments) = run.split_first()?;
        let named = Target::of(head, assigned).settled(&[]).map_or_else(|| head.text.clone(), |settled| settled.text);
        let pieces = Pathed::lexed(&named);
        let program = match pieces.as_deref() {
            Some([Pathed::Directory, .., Pathed::Base(base)]) => (*base).to_owned(),
            Some([..]) | None => named.clone(),
        };
        let spoken = Found::unflagged::<Speaking>(arguments)
            .iter()
            .filter(|word| Dashed::of(&word.text).is_none())
            .take(2)
            .map(|word| word.text.clone())
            .collect();
        Some(Ran { program, spoken })
    }
}

impl Target {
    pub(super) fn of(word: &Word, assigned: &[Assigned]) -> Target {
        Target { text: word.text.clone(), parts: word.parts.clone() }.known(assigned)
    }
}

impl Walk {
    fn read(command: &str, reach: Reach) -> Result<Walk, Unreadable> {
        Reading::commands(command, reach).map(|commands| commands.walked(&[]))
    }
}

impl Stepping for Walk {
    type Item = Simple;

    fn stepped(self, simple: Simple) -> Walk {
        let Walk { directory: here, assigned, acts, commands } = self;
        let Simple { words, written, scripts } = simple;
        let spoken: Vec<&Word> = words.iter().collect();
        let run = Found::unassigned(&spoken);
        let found = Found::command(&run, &assigned);
        let ran = Ran::of(&run, &assigned).map(Act::Ran);
        let own = run.into_iter().chain(&written).map(|word| word.clone().known(&assigned));
        let command = Some(own.collect::<Vec<Word>>()).filter(|typed| !typed.is_empty());
        let (said, deeper): (Vec<Vec<Act>>, Vec<Vec<Vec<Word>>>) = scripts
            .into_iter()
            .map(|script| script.walked(&assigned))
            .map(|inner| (inner.acts, inner.commands))
            .unzip();
        let placed = ran.into_iter().chain(found.acts).chain(said.into_iter().flatten()).map(|act| act.beneath(&here));
        let recorded = Assigned::recorded(&spoken, &assigned);
        Walk {
            acts: acts.into_iter().chain(placed).collect(),
            commands: commands.into_iter().chain(command).chain(deeper.into_iter().flatten()).collect(),
            assigned: assigned.into_iter().chain(recorded).collect(),
            directory: match found.changed {
                Some(changed) => here.changed(changed),
                None => here,
            },
        }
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
        let [Assigning::Name(name), Assigning::Value(written)] = Whole::exactly(text)? else { return None };
        let head = Some(written).filter(|value| !value.is_empty()).map(|value| Part::Text(value.to_owned()));
        let value = Word { parts: head.into_iter().chain(rest.iter().cloned()).collect(), ..Word::default() };
        Some(Assigned { name: name.to_owned(), parts: Target::of(&value, earlier).parts })
    }
}

impl Found {
    fn command(run: &[&Word], assigned: &[Assigned]) -> Found {
        let Some((head, arguments)) = run.split_first() else { return Found::default() };
        match Spelling::of(&head.text) {
            Some(Spelling::Git) => {
                let commanded = Found::commanded(arguments, assigned);
                let pushed = Found::pushed(commanded.as_ref());
                let branched = Found::branched(commanded.as_ref(), assigned);
                Found { acts: pushed.into_iter().chain(branched).collect(), changed: None }
            }
            Some(Spelling::Cd) => {
                let target = arguments.iter().find(|word| Dashed::of(&word.text).is_none());
                let changed = target.map_or(Changed::Unknown, |word| Changed::from(Target::of(word, assigned)));
                Found { acts: Vec::new(), changed: Some(changed) }
            }
            Some(Spelling::Keyword | Spelling::Assignment | Spelling::Export) | None => Found::default(),
        }
    }

    fn unassigned<'word>(run: &[&'word Word]) -> Vec<&'word Word> {
        run.iter().copied().skip_while(|word| Spelling::of(&word.text) == Some(Spelling::Assignment)).collect()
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
                let path = adding.then(|| Found::unflagged::<Branching>(options).first()).flatten()?;
                let directory = git.at.clone().changed(Changed::To(Target::of(path, assigned)));
                Some(Act::Branched { directory, branch: named })
            }
            Some(Branching::Add | Branching::Named | Branching::Valued | Branching::Flag) | None => None,
        }
    }
}
