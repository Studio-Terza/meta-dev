use grammar::shell::Word;

use crate::refusal::Refusal;
use crate::ruled::Ruled;
use crate::spelled::Program;

#[derive(Debug)]
pub(crate) struct Commands(Vec<Vec<Word>>);

impl From<Vec<Vec<Word>>> for Commands {
    fn from(read: Vec<Vec<Word>>) -> Commands {
        Commands(read)
    }
}

impl From<Commands> for Ruled {
    fn from(commands: Commands) -> Ruled {
        commands.0.iter().find_map(|words| Refusal::of(words)).map_or(Ruled::Allowed, Ruled::Refused)
    }
}

impl Refusal {
    fn of(words: &[Word]) -> Option<Refusal> {
        let (head, targets) = words.split_first()?;
        match head.read()? {
            Program::Deletes => {
                let listed = targets.iter().all(|word| word.literal().is_some());
                (!listed).then(|| Refusal::Unlisted(head.clone()))
            }
            Program::Runs => Some(Refusal::Unread(head.clone())),
        }
    }
}
