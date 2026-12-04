use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Not;

use design_messages::{Lined, Quote, Said, Unabridged};
use json_ports::{Decode, Json};
use transcript_ports::{Body, Uuid};

use super::super::super::crew::{Prompt, Reply};
use crate::cli::request::ignored::Ignored;
use invariants::Ignoring;

#[derive(Debug)]
pub struct Asked {
    question: Body,
    moment: Moment,
    length: Length,
    format: Format,
    chunk: usize,
    cut: Option<usize>,
    kept: usize,
    ranked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Headed,
    Json,
    Numbered,
    NumberedCached,
    NumberedLines,
    NumberedTwoLines,
}

#[derive(Debug, serde::Serialize)]
struct Entry<'said> {
    n: usize,
    #[serde(flatten)]
    said: &'said Said,
}

#[derive(Debug, serde::Serialize)]
struct Passage<'quote> {
    number: usize,
    quote: &'quote Quote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    Sentences,
    Short,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    Stopping,
    Briefing,
}

#[derive(Debug)]
pub struct Reading<'history> {
    chunks: Vec<&'history [Said]>,
    prompts: Vec<Prompt>,
    format: Format,
    cut: Option<usize>,
}

#[derive(Debug)]
pub struct Trimming<'asked> {
    asked: &'asked Asked,
    quotes: Vec<String>,
}

#[derive(Debug, serde::Deserialize)]
struct Picked {
    uuid: Uuid,
    quote: Body,
}

#[derive(Debug, PartialEq)]
pub struct Answers(Vec<Quote>);

#[derive(Debug)]
pub struct Selecting<'asked> {
    asked: &'asked Asked,
    shown: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct Replied<'reply>(&'reply Reply);

impl Asked {
    pub fn new(said: &Body, moment: Moment) -> Asked {
        Asked {
            question: said.clone(),
            moment,
            length: Length::Sentences,
            format: Format::Headed,
            chunk: Reading::CHUNK,
            cut: None,
            kept: Answers::KEPT,
            ranked: false,
        }
    }

    pub fn ranking(self, ranked: bool) -> Asked {
        Asked { ranked, ..self }
    }

    pub fn ranked(&self) -> bool {
        self.ranked
    }

    pub fn chunked(self, chunk: usize) -> Asked {
        Asked { chunk, ..self }
    }

    pub fn cut(self, cut: Option<usize>) -> Asked {
        Asked { cut, ..self }
    }

    pub fn keeping(self, kept: usize) -> Asked {
        Asked { kept, ..self }
    }

    pub fn kept(&self) -> usize {
        self.kept
    }

    fn spelled(&self) -> String {
        match self.kept {
            8 => "eight".to_owned(),
            16 => "sixteen".to_owned(),
            other => other.to_string(),
        }
    }

    pub fn quoting(self, length: Length) -> Asked {
        Asked { length, ..self }
    }

    pub fn formatted(self, format: Format) -> Asked {
        Asked { format, ..self }
    }

    fn selecting(&self, chunk: &[Said]) -> Selecting<'_> {
        let shown = match self.format {
            Format::Headed => chunk.iter().map(|said| Unabridged::from(said).to_string()).collect(),
            Format::Json => vec![Json::written(chunk).ignoring(Ignored::Unpicked).unwrap_or_default()],
            Format::Numbered | Format::NumberedCached => {
                let entries: Vec<Entry<'_>> = chunk.iter().zip(1..).map(|(said, n)| Entry { n, said }).collect();
                vec![Json::written(&entries).ignoring(Ignored::Unpicked).unwrap_or_default()]
            }
            Format::NumberedLines | Format::NumberedTwoLines => {
                let entries: Vec<Lined<'_>> = chunk.iter().zip(1..).map(|(said, n)| Lined::new(n, said)).collect();
                vec![Json::written(&entries).ignoring(Ignored::Unpicked).unwrap_or_default()]
            }
        };
        Selecting { asked: self, shown }
    }

    pub fn reading<'history>(&self, history: &'history [Said]) -> Reading<'history> {
        let chunks: Vec<&[Said]> = history.chunks(self.chunk.max(1)).collect();
        let prompts = chunks.iter().map(|chunk| Prompt::from(&self.selecting(chunk))).collect();
        Reading { chunks, prompts, format: self.format, cut: self.cut }
    }

    pub fn trimming(&self, quotes: &[Quote]) -> Trimming<'_> {
        let quotes = match self.format {
            Format::Headed => quotes.iter().zip(1..).map(|(quote, number)| format!("{number}. {quote}")).collect(),
            Format::Json
            | Format::Numbered
            | Format::NumberedCached
            | Format::NumberedLines
            | Format::NumberedTwoLines => {
                let numbered: Vec<Passage<'_>> =
                    quotes.iter().zip(1..).map(|(quote, number)| Passage { number, quote }).collect();
                vec![Json::written(&numbered).ignoring(Ignored::Unpicked).unwrap_or_default()]
            }
        };
        Trimming { asked: self, quotes }
    }
}

impl Reading<'_> {
    const CHUNK: usize = 300;

    pub fn prompts(&self) -> &[Prompt] {
        &self.prompts
    }

    pub fn quoted(&self, heard: &[Option<Reply>]) -> Vec<Vec<Quote>> {
        self.chunks
            .iter()
            .zip(heard)
            .map(|(chunk, read)| {
                read.as_ref().map_or_default(|reply| match self.format {
                    Format::Numbered | Format::NumberedCached => Answers::numbered(reply, chunk, self.cut),
                    Format::NumberedLines => Answers::lined(reply, chunk, usize::MAX),
                    Format::NumberedTwoLines => Answers::lined(reply, chunk, 2),
                    Format::Headed | Format::Json => Answers::quoted(reply, chunk),
                })
            })
            .collect()
    }
}

impl<'reply> From<&'reply Reply> for Replied<'reply> {
    fn from(reply: &'reply Reply) -> Replied<'reply> {
        Replied(reply)
    }
}

impl Replied<'_> {
    pub fn listed<T: Decode>(self) -> Vec<T> {
        Json::read(&self.braced('[', ']')).ignoring(Ignored::Unpicked).unwrap_or_default()
    }

    pub fn single<T: Decode>(self) -> Option<T> {
        Json::read(&self.braced('{', '}')).ignoring(Ignored::Unpicked)
    }

    fn braced(self, open: char, close: char) -> String {
        let letters: Vec<char> = self.0.as_ref().chars().collect();
        let start = letters.iter().position(|letter| *letter == open).unwrap_or(letters.len());
        let end = letters.iter().rposition(|letter| *letter == close).map_or(start, |last| last + 1);
        letters.get(start..end).unwrap_or_default().iter().collect()
    }
}

impl Answers {
    const KEPT: usize = 8;

    pub fn quotes(&self) -> &[Quote] {
        &self.0
    }

    pub fn kept(reply: &Reply, quotes: &[Quote], cap: usize, ranked: bool) -> Option<Answers> {
        if ranked {
            let mut seen: BTreeSet<usize> = BTreeSet::new();
            let kept: Vec<Quote> = Replied(reply)
                .listed::<usize>()
                .into_iter()
                .filter(|number| seen.insert(*number))
                .filter_map(|number| quotes.get(number.checked_sub(1)?).cloned())
                .take(cap)
                .collect();
            return kept.is_empty().not().then_some(Answers(kept));
        }
        let named: BTreeSet<usize> = Replied(reply).listed::<usize>().into_iter().collect();
        let kept: Vec<Quote> = quotes
            .iter()
            .zip(1..)
            .filter(|(_quote, number)| named.contains(number))
            .map(|(quote, _number)| quote.clone())
            .take(cap)
            .collect();
        kept.is_empty().not().then_some(Answers(kept))
    }

    pub fn quoted(reply: &Reply, candidates: &[Said]) -> Vec<Quote> {
        let picked: Vec<Picked> = Replied(reply).listed();
        picked
            .iter()
            .filter_map(|pick| candidates.iter().find_map(|said| said.quoted(&pick.uuid, &pick.quote)))
            .collect()
    }

    pub fn lined(reply: &Reply, candidates: &[Said], most: usize) -> Vec<Quote> {
        let entries: Vec<Vec<usize>> = Replied(reply).listed();
        let mut picked: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        entries.iter().filter_map(|entry| entry.split_first()).for_each(|(n, lines)| {
            picked.entry(*n).or_default().extend(lines.iter().copied().take(most));
        });
        picked.iter().filter_map(|(n, lines)| candidates.get(n.checked_sub(1)?)?.lined(lines)).collect()
    }

    pub fn numbered(reply: &Reply, candidates: &[Said], cut: Option<usize>) -> Vec<Quote> {
        let picked: BTreeSet<usize> = Replied(reply).listed::<usize>().into_iter().collect();
        picked
            .iter()
            .filter_map(|n| candidates.get(n.checked_sub(1)?))
            .filter_map(|said| {
                let body: &Body = said.as_ref();
                let shown = match cut {
                    Some(letters) => Body::try_new(body.as_ref().chars().take(letters).collect::<String>()).ok()?,
                    None => body.clone(),
                };
                said.quoted(said.as_ref(), &shown)
            })
            .collect()
    }
}

impl fmt::Display for Selecting<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.asked.format == Format::NumberedCached {
            return write!(
                formatter,
                "Below is a JSON list of earlier messages from the owner, each with its number n, its uuid, its timestamp, its body and, when it replied to the lead, the lead's message it answered.\n\n{}\n\n\
                 After the list comes a message from an AI agent. List every message above that bears on it: an earlier answer to anything it asks, a decision, rule, preference or instruction it should follow, or the next step the owner set. A missed message costs far more than an extra one, so when unsure, include it.\n\
                 Reply with JSON only, no prose and no code fence: a list of the numbers n of those messages, such as [12, 3]. Reply [] if none bear on it.\n\n{}\n{}",
                self.shown.join(""),
                self.asked.moment,
                self.asked.question
            );
        }
        if self.asked.format == Format::NumberedLines {
            return write!(
                formatter,
                "{}\n{}\n\n\
                 Below is a JSON list of earlier messages from the owner, each with its number n, its uuid, its timestamp, its body as lines keyed by line number and, when it replied to the lead, the lead's message it answered.\n\
                 List every message that bears on the message above: an earlier answer to anything it asks, a decision, rule, preference or instruction it should follow, or the next step the owner set. A missed message costs far more than an extra one, so when unsure, include it. For each, give the lines that bear on it.\n\
                 Reply with JSON only, no prose and no code fence: a list with one entry per message, its number n followed by the numbers of its lines that bear on it, such as [[12, 1, 3], [3, 2]]. Reply [] if none bear on it.\n\n{}",
                self.asked.moment,
                self.asked.question,
                self.shown.join("")
            );
        }
        if self.asked.format == Format::NumberedTwoLines {
            return write!(
                formatter,
                "{}\n{}\n\n\
                 Below is a JSON list of earlier messages from the owner, each with its number n, its uuid, its timestamp, its body as lines keyed by line number and, when it replied to the lead, the lead's message it answered.\n\
                 List every message that bears on the message above: an earlier answer to anything it asks, a decision, rule, preference or instruction it should follow, or the next step the owner set. A missed message costs far more than an extra one, so when unsure, include it. For each, give at most the two lines that bear most on it.\n\
                 Reply with JSON only, no prose and no code fence: a list with one entry per message, its number n followed by the numbers of at most two of its lines, such as [[12, 1, 3], [3, 2]]. Reply [] if none bear on it.\n\n{}",
                self.asked.moment,
                self.asked.question,
                self.shown.join("")
            );
        }
        if self.asked.format == Format::Numbered {
            return write!(
                formatter,
                "{}\n{}\n\n\
                 Below is a JSON list of earlier messages from the owner, each with its number n, its uuid, its timestamp, its body and, when it replied to the lead, the lead's message it answered.\n\
                 List every message that bears on the message above: an earlier answer to anything it asks, a decision, rule, preference or instruction it should follow, or the next step the owner set. A missed message costs far more than an extra one, so when unsure, include it.\n\
                 Reply with JSON only, no prose and no code fence: a list of the numbers n of those messages, such as [12, 3]. Reply [] if none bear on it.\n\n{}",
                self.asked.moment,
                self.asked.question,
                self.shown.join("")
            );
        }
        if self.asked.format == Format::Json {
            return write!(
                formatter,
                "{}\n{}\n\n\
                 Below is a JSON list of earlier messages from the owner, each with its uuid, its timestamp, its body and, when it replied to the lead, the lead's message it answered.\n\
                 List every passage that bears on the message: an earlier answer to anything it asks, a decision, rule, preference or instruction it should follow, or the next step the owner set. A missed passage costs far more than an extra one, so when unsure, include it.\n\
                 Reply with JSON only, no prose and no code fence: a list of {{\"uuid\": the full uuid of the message, \"quote\": an excerpt of its body copied exactly, character for character, one or two sentences}}. Reply [] if none bear on it.\n\n{}",
                self.asked.moment,
                self.asked.question,
                self.shown.join("")
            );
        }
        write!(
            formatter,
            "{}\n{}\n\n\
             Below are earlier messages from the owner, each headed by [uuid timestamp].\n\
             List every passage that bears on the message: an earlier answer to anything it asks, a decision, rule, preference or instruction it should follow, or the next step the owner set. A missed passage costs far more than an extra one, so when unsure, include it.\n\
             Reply with JSON only, no prose and no code fence: a list of {{\"uuid\": the full uuid from the header, \"quote\": an excerpt of that message copied exactly, character for character, {}}}. Reply [] if none bear on it.\n\n{}",
            self.asked.moment,
            self.asked.question,
            self.asked.length,
            self.shown.join("\n\n")
        )
    }
}

impl fmt::Display for Length {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Length::Sentences => "one or two sentences",
            Length::Short => "the shortest excerpt that carries the passage's point, at most 20 words",
        })
    }
}

impl fmt::Display for Trimming<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.asked.format != Format::Headed {
            return write!(
                formatter,
                "{}\n{}\n\n\
                 Below is a JSON list of numbered passages the owner wrote earlier, each with its message uuid, its timestamp, its excerpt and, when it replied to the lead, the lead's message it answered.\n\
                 Keep only the passages the agent needs now: an earlier answer to what it asks, or a decision, rule, preference or next step that bears directly on what it says it will do. Keep at most {}.{}\n\
                 Reply with JSON only, no prose and no code fence: a list of passage numbers, such as [3, 1]. Reply [] if none bear on it.\n\n{}",
                self.asked.moment,
                self.asked.question,
                self.asked.spelled(),
                if self.asked.ranked { " List them most bearing first." } else { "" },
                self.quotes.join("")
            );
        }
        write!(
            formatter,
            "{}\n{}\n\n\
             Below, numbered, are passages the owner wrote earlier, each with its message uuid and timestamp.\n\
             Keep only the passages the agent needs now: an earlier answer to what it asks, or a decision, rule, preference or next step that bears directly on what it says it will do. Keep at most {}.\n\
             Reply with JSON only, no prose and no code fence: a list of passage numbers, such as [3, 1]. Reply [] if none bear on it.\n\n{}",
            self.asked.moment,
            self.asked.question,
            self.asked.kept,
            self.quotes.join("\n")
        )
    }
}

impl fmt::Display for Moment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Moment::Stopping => "An AI agent just ended its turn with this message to its owner:",
            Moment::Briefing => {
                "An AI agent is about to send this brief or message to another agent, who will act on it:"
            }
        })
    }
}

impl fmt::Display for Answers {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "Earlier owner words bearing on this:")?;
        self.0.iter().try_for_each(|quote| writeln!(formatter, "{quote}"))
    }
}
