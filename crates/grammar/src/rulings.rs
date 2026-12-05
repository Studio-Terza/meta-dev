use std::fmt;

use derive::Foreign;
use invariants::Ignoring;
use logos::Logos;

use crate::day::Day;
use crate::{Grammar, Prefixed, Unlexed, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Opening {
    #[token("Earlier owner rulings bearing on this, by level:\n")]
    Heading,
    #[token("ideal: ")]
    Ideal,
    #[token("high: ")]
    High,
    #[token("feature: ")]
    Feature,
    #[token("impl: ")]
    Impl,
    #[token("  ")]
    Quote,
    #[token("    ")]
    Continued,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Labelled {
    #[regex(r"[^\p{White_Space}]([^\n]*[^\p{White_Space}])?", allow_greedy = true)]
    Label,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Stamp<'text> {
    #[regex("[A-Za-z0-9_-]{1,8}", |lexer| lexer.slice())]
    Short(&'text str),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Gap {
    #[token(" ")]
    Space,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Dated<'text> {
    #[regex("[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])", |lexer| lexer.slice())]
    Day(&'text str),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Joint {
    #[token(", answering \"")]
    Asking,
    #[token(": ")]
    Said,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Question<'text> {
    #[regex("[^\"\n]+", |lexer| lexer.slice(), allow_greedy = true)]
    Text(&'text str),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Closing {
    #[token("\": ")]
    Closed,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    #[regex("[^\n]+", allow_greedy = true)]
    Text,
    #[token("\n")]
    Break,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, strum::IntoStaticStr)]
#[strum(serialize_all = "lowercase")]
pub enum Level {
    Ideal,
    High,
    Feature,
    Impl,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Rulings<'text> {
    ruled: Vec<Ruled<'text>>,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Ruled<'text> {
    level: Level,
    label: &'text str,
    quoted: Vec<Quoted<'text>>,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Quoted<'text> {
    short: &'text str,
    day: &'text str,
    asked: Option<&'text str>,
    said: Vec<&'text str>,
}

#[derive(Debug)]
enum Line<'text> {
    Ruled(Level, &'text str),
    Quoted(Quoted<'text>),
    Continued(&'text str),
}

impl Rulings<'_> {
    const HEADING: &'static str = "Earlier owner rulings bearing on this, by level:";
    const ASKED: &'static str = ", answering \"";
    const CLOSED: &'static str = "\": ";
    const SAID: &'static str = ": ";
}

impl<'text> Grammar<'text> for Rulings<'text> {
    fn read(text: &'text str) -> Option<Rulings<'text>> {
        let Prefixed { token: Opening::Heading, rest } = Whole::prefixed::<Opening>(text)? else {
            return None;
        };
        let broken = Piece::broken(rest);
        let (&"", whole) = broken.split_last()? else {
            return None;
        };
        let lines = whole.iter().map(|line| Line::read(line)).collect::<Option<Vec<Line<'text>>>>()?;
        lines.into_iter().try_fold(Rulings { ruled: Vec::new() }, Rulings::heard)
    }
}

impl<'text> Rulings<'text> {
    #[must_use]
    pub fn new(ruled: Vec<Ruled<'text>>) -> Rulings<'text> {
        Rulings { ruled }
    }

    #[must_use]
    pub fn ruled(&self) -> &[Ruled<'text>] {
        &self.ruled
    }

    fn heard(mut self, line: Line<'text>) -> Option<Rulings<'text>> {
        match line {
            Line::Ruled(level, label) => {
                self.ruled.push(Ruled { level, label, quoted: Vec::new() });
                Some(self)
            }
            Line::Quoted(quoted) => self.ruled.last_mut().map(|ruled| ruled.quoted.push(quoted)).map(|()| self),
            Line::Continued(said) => {
                let last = self.ruled.last_mut().and_then(|ruled| ruled.quoted.last_mut());
                last.map(|quoted| quoted.said.push(said)).map(|()| self)
            }
        }
    }

    fn written(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "{}", Rulings::HEADING)?;
        self.ruled.iter().try_for_each(|ruled| ruled.written(formatter))
    }
}

impl<'text> Ruled<'text> {
    #[must_use]
    pub fn new(level: Level, label: &'text str, quoted: Vec<Quoted<'text>>) -> Option<Ruled<'text>> {
        Ruled::labelled(label).map(|labelled| Ruled { level, label: labelled, quoted })
    }

    #[must_use]
    pub fn quoted(&self) -> &[Quoted<'text>] {
        &self.quoted
    }

    fn labelled(label: &'text str) -> Option<&'text str> {
        Whole::exactly::<Labelled, 1>(label).map(|[Labelled::Label]| label)
    }

    fn written(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let level: &'static str = self.level.into();
        writeln!(formatter, "{level}: {}", self.label)?;
        self.quoted.iter().try_for_each(|quoted| quoted.written(formatter))
    }
}

impl<'text> Quoted<'text> {
    const SHORT: usize = 8;
    const DAY: usize = 10;

    #[must_use]
    pub fn new(uuid: &'text str, at: &'text str, asked: Option<&'text str>, said: &'text str) -> Option<Quoted<'text>> {
        let short = uuid.get(..Quoted::SHORT).unwrap_or(uuid);
        let day = at.get(..Quoted::DAY)?;
        Whole::exactly::<Stamp<'text>, 1>(short)?;
        Day::read(day)?;
        let question = asked.filter(|question| Whole::exactly::<Question<'_>, 1>(question).is_some());
        Some(Quoted { short, day, asked: question, said: Piece::broken(said) })
    }

    #[must_use]
    pub fn short(&self) -> &'text str {
        self.short
    }

    fn read(line: &'text str) -> Option<Quoted<'text>> {
        let Prefixed { token: Stamp::Short(short), rest: spaced } = Whole::prefixed::<Stamp<'text>>(line)?;
        let Prefixed { token: Gap::Space, rest: dated } = Whole::prefixed::<Gap>(spaced)?;
        let Prefixed { token: Dated::Day(day), rest: joined } = Whole::prefixed::<Dated<'text>>(dated)?;
        let Prefixed { token: joint, rest: after } = Whole::prefixed::<Joint>(joined)?;
        let (asked, said) = match joint {
            Joint::Said => (None, after),
            Joint::Asking => {
                let Prefixed { token: Question::Text(question), rest: closing } =
                    Whole::prefixed::<Question<'text>>(after)?;
                let Prefixed { token: Closing::Closed, rest: said } = Whole::prefixed::<Closing>(closing)?;
                (Some(question), said)
            }
        };
        Some(Quoted { short, day, asked, said: vec![said] })
    }

    fn written(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let joint = self.asked.map_or_else(
            || Rulings::SAID.to_owned(),
            |question| format!("{}{question}{}", Rulings::ASKED, Rulings::CLOSED),
        );
        let (first, rest) = self.said.split_first().map_or(("", &[][..]), |(first, rest)| (*first, rest));
        writeln!(formatter, "  {} {}{joint}{first}", self.short, self.day)?;
        rest.iter().try_for_each(|line| writeln!(formatter, "    {line}"))
    }
}

impl Piece {
    fn broken(text: &str) -> Vec<&str> {
        let pieces = Piece::lexer(text).spanned();
        pieces.fold(vec![""], |mut lines, (piece, span)| match piece.ignoring(Unlexed::NotThisGrammar) {
            Some(Piece::Text) => {
                lines.pop();
                lines.push(text.get(span).unwrap_or_default());
                lines
            }
            Some(Piece::Break) => {
                lines.push("");
                lines
            }
            None => lines,
        })
    }
}

impl<'text> Line<'text> {
    fn read(line: &'text str) -> Option<Line<'text>> {
        let Prefixed { token, rest } = Whole::prefixed::<Opening>(line)?;
        match token {
            Opening::Heading => None,
            Opening::Ideal => Line::ruled(Level::Ideal, rest),
            Opening::High => Line::ruled(Level::High, rest),
            Opening::Feature => Line::ruled(Level::Feature, rest),
            Opening::Impl => Line::ruled(Level::Impl, rest),
            Opening::Quote => Quoted::read(rest).map(Line::Quoted),
            Opening::Continued => Some(Line::Continued(rest)),
        }
    }

    fn ruled(level: Level, label: &'text str) -> Option<Line<'text>> {
        Ruled::labelled(label).map(|labelled| Line::Ruled(level, labelled))
    }
}

impl fmt::Display for Rulings<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.written(formatter)
    }
}
