use std::collections::{BTreeMap, BTreeSet};

use design_messages::Said;
use grammar::letters::Letters;
use grammar::lines::Lines;
use invariants::Ignoring;
use json_ports::Json;
use serde::Deserialize;
use transcript_ports::{Body, Instant, Uuid};

use crate::cli::request::ignored::Ignored;

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
enum Entry {
    #[serde(rename = "user")]
    User { message: Message, timestamp: Instant },
    #[serde(rename = "assistant")]
    Assistant { message: Message, timestamp: Instant },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
struct Message {
    content: Content,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Content {
    Said(String),
    Blocks(Vec<Block>),
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
enum Block {
    #[serde(rename = "text")]
    Text { text: String },
    #[serde(rename = "tool_use")]
    Tool { name: String, input: Input },
    #[serde(other)]
    Other,
}

#[derive(Debug, Default, Deserialize)]
struct Input {
    #[serde(default)]
    file_path: Option<String>,
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    new_string: Option<String>,
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    prompt: Option<String>,
    #[serde(default)]
    description: Option<String>,
}

#[derive(Debug)]
pub struct Stop {
    said: Body,
    at: Instant,
    injected: String,
    touched: String,
}

#[derive(Debug)]
struct Edit {
    at: Instant,
    stem: String,
    text: String,
}

#[derive(Debug, Default)]
pub struct Log {
    last: Option<Body>,
    touched: String,
    stops: Vec<Stop>,
    edits: Vec<Edit>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Detail {
    stem: String,
    number: u32,
}

#[derive(Debug)]
pub struct Specs {
    details: BTreeMap<Detail, String>,
    edited: BTreeMap<Detail, Vec<Instant>>,
    seen: BTreeMap<String, Instant>,
}

#[derive(Debug, Deserialize)]
pub struct Pull {
    number: u32,
    body: String,
}

#[derive(Debug, Default)]
pub struct Scope {
    details: BTreeSet<Detail>,
}

impl Log {
    const INJECTED: &'static str = "Earlier owner words bearing on this:\n";
    const ESCAPED: &'static str = "Earlier owner words bearing on this:";
    const LEAD: &'static str = "\"type\":\"assistant\"";
    const SPECS: &'static str = "/transcripts/specs/";
    const MARKDOWN: &'static str = ".md";

    pub fn read(log: &str) -> Log {
        Lines::from(log)
            .into_iter()
            .filter(|line| line.contains(Log::ESCAPED) || line.contains(Log::LEAD))
            .filter_map(|line| Json::read::<Entry>(&line).ignoring(Ignored::Unlogged))
            .fold(Log::default(), Log::heard)
    }

    pub fn stops(&self) -> &[Stop] {
        &self.stops
    }

    pub fn specs(&self, current: &BTreeMap<String, String>) -> Specs {
        Specs::read(current, &self.edits)
    }

    fn heard(mut self, entry: Entry) -> Log {
        match entry {
            Entry::Assistant { message, timestamp } => {
                let Content::Blocks(blocks) = message.content else { return self };
                let texts: Vec<String> = blocks
                    .into_iter()
                    .filter_map(|block| match block {
                        Block::Text { text } => Some(text),
                        Block::Tool { name, input } => {
                            self.edited(&name, &input, &timestamp);
                            self.touched.push_str(&input.shown());
                            None
                        }
                        Block::Other => None,
                    })
                    .collect();
                self.touched.push_str(&texts.concat());
                let written =
                    texts.first().and_then(|_first| Body::try_new(texts.join("\n")).ignoring(Ignored::Unlogged));
                Log { last: written.or(self.last), ..self }
            }
            Entry::User { message: Message { content: Content::Said(text) }, timestamp } => {
                self.injected(text, timestamp)
            }
            Entry::User { .. } | Entry::Other => self,
        }
    }

    fn edited(&mut self, name: &str, input: &Input, at: &Instant) {
        let file = input.file_path.as_deref().unwrap_or_default();
        let named = file
            .match_indices(Log::SPECS)
            .next()
            .and_then(|(start, _specs)| file.get(start.saturating_add(Log::SPECS.len())..))
            .and_then(|rest| {
                let cut = rest.len().checked_sub(Log::MARKDOWN.len())?;
                (rest.get(cut..) == Some(Log::MARKDOWN)).then_some(())?;
                rest.get(..cut)
            })
            .filter(|stem| !stem.contains('/'));
        let written = match name {
            "Edit" => input.new_string.clone(),
            "Write" => input.content.clone(),
            _ => None,
        };
        let edit = named.zip(written).map(|(stem, text)| Edit { at: at.clone(), stem: stem.to_owned(), text });
        self.edits.extend(edit);
    }

    fn injected(mut self, text: String, at: Instant) -> Log {
        let injected = Some(text).filter(|said| said.contains(Log::INJECTED));
        let last = self.last.clone();
        let stop = last.zip(injected).map(|(said, quotes)| Stop {
            said,
            at,
            injected: quotes,
            touched: std::mem::take(&mut self.touched),
        });
        self.stops.extend(stop);
        self
    }
}

impl Input {
    fn shown(&self) -> String {
        [&self.file_path, &self.command, &self.new_string, &self.content, &self.prompt, &self.description]
            .into_iter()
            .flatten()
            .fold(String::new(), |mut shown, text| {
                shown.push_str(text);
                shown.push('\n');
                shown
            })
    }
}

impl Stop {
    pub fn said(&self) -> &Body {
        &self.said
    }

    pub fn at(&self) -> &Instant {
        &self.at
    }

    pub fn gold(&self, history: &[Said]) -> BTreeSet<Uuid> {
        history
            .iter()
            .map(AsRef::<Uuid>::as_ref)
            .filter(|uuid| self.injected.contains(&format!("\n{uuid} ")))
            .cloned()
            .collect()
    }

    pub fn scope(&self, specs: &Specs, pulls: &[Pull]) -> Scope {
        let cited = Scope::cited(&self.touched, specs);
        let pulled = Scope::pulled(&self.touched).into_iter().flat_map(|number| {
            pulls.iter().filter(move |pull| pull.number == number).flat_map(|pull| Scope::cited(&pull.body, specs))
        });
        let filed =
            specs.stems().filter(|stem| self.touched.contains(&format!("{}{stem}{}", Log::SPECS, Log::MARKDOWN)));
        let whole: Vec<Detail> = filed.flat_map(|stem| specs.of(stem)).collect();
        Scope { details: cited.into_iter().chain(pulled).chain(whole).collect() }
    }
}

impl Specs {
    const DETAIL: char = 'D';
    const PROBE: usize = 60;
    const PROBED: usize = 20;
    const CITE: usize = 8;

    fn read(current: &BTreeMap<String, String>, edits: &[Edit]) -> Specs {
        let details: BTreeMap<Detail, String> = current
            .iter()
            .flat_map(|(stem, text)| {
                Lines::from(text.as_str()).into_iter().filter_map(move |line| {
                    let number = Specs::numbered(&line)?;
                    Some((Detail { stem: stem.clone(), number }, line))
                })
            })
            .fold(BTreeMap::new(), |mut details, (detail, line)| {
                let joined: &mut String = details.entry(detail).or_default();
                joined.push_str(&line);
                joined.push('\n');
                details
            });
        let edited = edits.iter().fold(BTreeMap::<Detail, Vec<Instant>>::new(), |mut edited, edit| {
            let probe: String = edit.text.chars().take_while(|letter| *letter != '\n').take(Specs::PROBE).collect();
            let probing = probe.chars().filter(|letter| !letter.is_whitespace()).count() >= Specs::PROBED;
            details
                .iter()
                .filter(|(detail, text)| {
                    detail.stem == edit.stem
                        && ((probing && text.contains(probe.as_str()))
                            || edit.text.contains(&format!("\n{}{} ", Specs::DETAIL, detail.number))
                            || edit.text.get(..Specs::heading(detail.number).len())
                                == Some(Specs::heading(detail.number).as_str()))
                })
                .for_each(|(detail, _text)| edited.entry(detail.clone()).or_default().push(edit.at.clone()));
            edited
        });
        let seen = edits.iter().fold(BTreeMap::<String, Instant>::new(), |held, edit| {
            Specs::tokens(&edit.text).into_iter().fold(held, |mut seen, token| {
                let first = seen.entry(token).or_insert_with(|| edit.at.clone());
                *first = first.clone().min(edit.at.clone());
                seen
            })
        });
        Specs { details, edited, seen }
    }

    fn numbered(line: &str) -> Option<u32> {
        let (head, rest) = (line.get(..1)?, line.get(1..)?);
        (head.chars().eq([Specs::DETAIL])).then_some(())?;
        let length = rest.chars().take_while(char::is_ascii_digit).count();
        (rest.chars().nth(length) == Some(' ')).then_some(())?;
        Scope::number(rest)
    }

    fn tokens(text: &str) -> BTreeSet<String> {
        Letters::words(text)
            .filter(|word| word.len() == Specs::CITE && word.chars().all(|letter| letter.is_ascii_hexdigit()))
            .map(str::to_owned)
            .collect()
    }

    fn heading(number: u32) -> String {
        format!("{}{number} ", Specs::DETAIL)
    }

    fn stems(&self) -> impl Iterator<Item = &str> + '_ {
        let stems: BTreeSet<&str> = self.details.keys().map(|detail| detail.stem.as_str()).collect();
        stems.into_iter()
    }

    fn of<'specs>(&'specs self, stem: &'specs str) -> impl Iterator<Item = Detail> + 'specs {
        self.details.keys().filter(move |detail| detail.stem == stem).cloned()
    }

    fn known(&self, detail: Detail) -> Option<Detail> {
        self.details.contains_key(&detail).then_some(detail)
    }

    pub fn candidates<'history>(&self, scope: &Scope, history: &'history [Said], now: &Instant) -> Vec<&'history Said> {
        let cites: BTreeSet<String> = scope
            .details
            .iter()
            .filter_map(|detail| self.details.get(detail))
            .flat_map(|text| Specs::tokens(text))
            .filter(|token| self.seen.get(token).is_none_or(|first| first < now))
            .collect();
        let since: Option<&Instant> = scope
            .details
            .iter()
            .filter_map(|detail| self.edited.get(detail)?.iter().filter(|at| *at < now).max())
            .min();
        history
            .iter()
            .filter(|said| AsRef::<Instant>::as_ref(*said) < now)
            .filter(|said| {
                let uuid: &Uuid = AsRef::as_ref(*said);
                let prefix: String = uuid.to_string().chars().take(Specs::CITE).collect();
                let at: &Instant = AsRef::as_ref(*said);
                cites.contains(&prefix) || since.is_some_and(|edit| at > edit)
            })
            .collect()
    }
}

impl Scope {
    const HASH: &'static str = "#D";
    const SPACED: &'static str = " D";
    const RADIX: u32 = 10;

    fn cited(text: &str, specs: &Specs) -> Vec<Detail> {
        let hashed = text.match_indices(Scope::HASH).filter_map(|(at, _hash)| {
            let before = text.get(..at)?;
            let stem: String = before
                .chars()
                .rev()
                .take_while(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || *letter == '-')
                .collect::<Vec<char>>()
                .into_iter()
                .rev()
                .collect();
            let number = Scope::number(text.get(at.saturating_add(Scope::HASH.len())..)?)?;
            Some(Detail { stem, number })
        });
        let spaced = specs.stems().flat_map(|stem| {
            let named = format!("{stem}{}", Scope::SPACED);
            text.match_indices(named.as_str())
                .filter_map(|(at, _named)| {
                    let number = Scope::number(text.get(at.saturating_add(named.len())..)?)?;
                    Some(Detail { stem: stem.to_owned(), number })
                })
                .collect::<Vec<Detail>>()
        });
        hashed.chain(spaced).filter_map(|detail| specs.known(detail)).collect()
    }

    fn number(text: &str) -> Option<u32> {
        let digits: Vec<u32> = text.chars().map_while(|letter| letter.to_digit(Scope::RADIX)).collect();
        digits.first()?;
        digits.into_iter().try_fold(0_u32, |number, digit| number.checked_mul(Scope::RADIX)?.checked_add(digit))
    }

    fn pulled(text: &str) -> BTreeSet<u32> {
        text.match_indices('#')
            .filter_map(|(at, _hash)| {
                let rest = text.get(at.saturating_add(1)..)?;
                let length = rest.chars().take_while(char::is_ascii_digit).count();
                (3..=4).contains(&length).then_some(())?;
                Scope::number(rest)
            })
            .collect()
    }

    pub fn len(&self) -> usize {
        self.details.len()
    }
}

impl Pull {
    pub fn read(text: &str) -> Vec<Pull> {
        Json::read(text).ignoring(Ignored::Unlogged).unwrap_or_default()
    }
}
