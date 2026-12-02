mod boundary;

use claude_ports::{Prompt, Reply};
use design_messages::{Quote, Said};
use invariants::Ignoring;
use timer_ports::Timeout;
use transcript_ports::Body;

use super::super::crew::{Asked, Tape};
use crate::cli::request::ignored::Ignored;
use boundary::Asked as Question;
pub use boundary::{Answers, Moment};

impl Answers {
    const TIMEOUT: Timeout = Timeout::new(120);

    pub fn searched(tape: &Tape<'_>, said: &Body, moment: Moment, history: &[Said]) -> Result<Option<Answers>, Asked> {
        let asked = Question::new(said, moment);
        let reading = asked.reading(history);
        let fanned = tape.fanned(reading.prompts(), tape.scratch(), Self::TIMEOUT)?;
        let replies: Vec<Option<Reply>> = fanned.into_iter().map(|reply| reply.ignoring(Ignored::Unreplied)).collect();
        let quoted: Vec<Quote> = reading.quoted(&replies).into_iter().flatten().collect();
        let trimmed = match quoted.first() {
            Some(_first) => {
                let trimming = Prompt::from(&asked.trimming(&quoted));
                tape.spoke(&trimming, tape.scratch(), Self::TIMEOUT)?.ignoring(Ignored::Unreplied)
            }
            None => None,
        };
        Ok(trimmed.and_then(|reply| Answers::kept(&reply, &quoted)))
    }
}
