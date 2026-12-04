mod boundary;

use design_messages::{Quote, Said};
use timer_ports::Timeout;
use transcript_ports::Body;

use super::super::crew::{Asked, Model, Prompt, Tape};
pub use boundary::Asked as Question;
pub use boundary::{Answers, Format, Length, Moment, Reading, Replied};

impl Answers {
    const TIMEOUT: Timeout = Timeout::new(120);

    pub fn searched(tape: &Tape<'_>, said: &Body, moment: Moment, history: &[Said]) -> Result<Option<Answers>, Asked> {
        let asked = Question::new(said, moment);
        let reading = asked.reading(history);
        let fanned = tape.fanned(Model::Haiku, reading.prompts(), Self::TIMEOUT)?;
        let quoted: Vec<Quote> = reading.quoted(&fanned).into_iter().flatten().collect();
        let trimmed = match quoted.first() {
            Some(_first) => tape.replied(Model::Haiku, &Prompt::from(&asked.trimming(&quoted)), Self::TIMEOUT)?,
            None => None,
        };
        Ok(trimmed.and_then(|reply| Answers::kept(&reply, &quoted, asked.kept(), asked.ranked())))
    }
}
