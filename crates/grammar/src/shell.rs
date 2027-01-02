mod lexeme;

use json_ports::{Ours, Provenance};
use logos::Logos;
use pipeline::{Frontier, Walk, Walked};

use crate::Whole;
use lexeme::{Assigning, Keyword, Lexeme, Line, Quoted};

#[derive(Debug, serde::Deserialize)]
pub struct Source(String);

#[derive(Debug)]
pub enum Commands {
    Plain(Vec<Vec<Word>>),
    Unreadable(Unreadable),
}

#[derive(serde::Serialize, Debug)]
#[serde(transparent)]
pub struct Unreadable {
    span: String,
}

#[derive(serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Word {
    text: String,
    #[serde(skip)]
    value: Option<String>,
    #[serde(skip)]
    quoting: Quoting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Quoting {
    Plain,
    Quoted,
}

#[derive(Debug)]
struct Assigned {
    name: String,
    value: Option<String>,
}

#[derive(Debug)]
struct Reading<'text> {
    rest: &'text str,
    frame: Frame<'text>,
    assigned: Vec<Assigned>,
    read: Vec<Vec<Word>>,
}

#[derive(Debug)]
struct Frame<'text> {
    within: Within<'text>,
    opened: &'text str,
    words: Vec<Word>,
    word: Option<Word>,
    target: Option<Target>,
    awaited: Vec<Word>,
}

#[derive(Debug)]
enum Within<'text> {
    Whole,
    Paren(Box<Frame<'text>>),
    Backtick(Box<Frame<'text>>),
    Quote(Box<Within<'text>>),
    Body(Box<Frame<'text>>, &'text str),
}

#[derive(Clone, Copy, Debug)]
enum Target {
    File,
    Heredoc,
}

impl Provenance for Unreadable {
    type Origin = Ours;
}

impl Provenance for Word {
    type Origin = Ours;
}

impl Source {
    #[must_use]
    pub fn commands(&self) -> Commands {
        let Source(text) = self;
        Walk::walked(Reading::opened(Within::Whole, text, text, Vec::new(), Vec::new()))
    }
}

impl Unreadable {
    const QUOTE: &'static str = "\"";
    const UNCLOSED: &'static str = "a `$(` or backtick that is never closed";
    const UNBODIED: &'static str = "a heredoc whose closing delimiter never comes";

    fn at<Going>(span: &str) -> Walked<Going, Commands> {
        Walked::Reached(Commands::Unreadable(Unreadable { span: span.to_owned() }))
    }
}

impl Word {
    fn known(text: &str, quoting: Quoting) -> Word {
        Word { text: text.to_owned(), value: Some(text.to_owned()), quoting }
    }

    fn expanded(text: &str, value: Option<String>) -> Word {
        Word { text: text.to_owned(), value, quoting: Quoting::Plain }
    }

    fn joined(self, next: &Word) -> Word {
        Word {
            text: [self.text.as_str(), &next.text].concat(),
            value: self.value.zip(next.value.as_ref()).map(|(value, more)| [value.as_str(), more].concat()),
            quoting: self.quoting.max(next.quoting),
        }
    }

    #[must_use]
    pub fn read<Token: for<'text> Whole<'text>>(&self) -> Option<Token> {
        Token::of(self.value.as_ref().unwrap_or(&self.text))
    }

    #[must_use]
    pub fn literal(&self) -> Option<&Word> {
        (self.value.as_ref() == Some(&self.text)).then_some(self)
    }

    fn keyword(&self) -> Option<Keyword> {
        Keyword::of(&self.text).filter(|_reserved| self.quoting == Quoting::Plain)
    }

    fn assigned(&self) -> Option<Assigned> {
        let [Assigning::Name(name), Assigning::Value(_)] = *Whole::lexed(&self.text)? else { return None };
        let value = self.value.as_ref().and_then(|value| {
            let [_, Assigning::Value(given)] = *Whole::lexed(value)? else { return None };
            Some(given.to_owned())
        });
        Some(Assigned { name: name.to_owned(), value })
    }
}

impl<'text> Frontier for Reading<'text> {
    type Reached = Commands;

    fn stepped(self) -> Walked<Reading<'text>, Commands> {
        match (&self.frame.within, self.rest) {
            (Within::Whole, "") => self.separated().then(|ended| Walked::Reached(Commands::Plain(ended.read))),
            (Within::Paren(_) | Within::Backtick(_), "") => Unreadable::at(Unreadable::UNCLOSED),
            (Within::Quote(_), "") => Unreadable::at(Unreadable::QUOTE),
            (Within::Body(..), "") => Walked::Going(self.closed()),
            (Within::Whole | Within::Paren(_) | Within::Backtick(_), _) => self.lexed::<Lexeme<'_>>(),
            (Within::Quote(_) | Within::Body(..), _) => self.lexed::<Quoted<'_>>(),
        }
    }
}

impl<'text> Reading<'text> {
    fn opened(
        within: Within<'text>,
        opened: &'text str,
        rest: &'text str,
        assigned: Vec<Assigned>,
        read: Vec<Vec<Word>>,
    ) -> Reading<'text> {
        let frame = Frame { within, opened, words: Vec::new(), word: None, target: None, awaited: Vec::new() };
        Reading { rest, frame, assigned, read }
    }

    fn lexed<Token>(self) -> Walked<Reading<'text>, Commands>
    where
        Token: Logos<'text, Source = str, Extras = ()> + Into<Lexeme<'text>>,
    {
        let Reading { rest: opened, frame, assigned, read } = self;
        let mut lexer = Token::lexer(opened);
        let lexeme = match lexer.next() {
            Some(Ok(token)) => token.into(),
            Some(Err(_)) | None => Lexeme::Unplain,
        };
        let slice = lexer.slice();
        let next = Reading { rest: opened.get(lexer.span().end..).unwrap_or_default(), frame, assigned, read };
        match (lexeme, &next.frame.within) {
            (Lexeme::Blank, _) => Walked::Going(next.worded()),
            (Lexeme::Separator, _) => next.separated(),
            (Lexeme::Newline, _) => next.separated().then(Reading::fed),
            (Lexeme::File, _) => Walked::Going(next.aimed(Target::File)),
            (Lexeme::Heredoc, _) => Walked::Going(next.aimed(Target::Heredoc)),
            (Lexeme::Literal(text), _) => Walked::Going(next.joined(Word::known(text, Quoting::Plain))),
            (Lexeme::Quoted(text), _) => Walked::Going(next.joined(Word::known(text, Quoting::Quoted))),
            (Lexeme::Variable(name), _) => {
                let latest = next.assigned.iter().rev().find(|earlier| earlier.name == name);
                let value = latest.and_then(|given| given.value.clone());
                Walked::Going(next.joined(Word::expanded(slice, value)))
            }
            (Lexeme::Opaque, _) => Walked::Going(next.joined(Word::expanded(slice, None))),
            (Lexeme::Close, Within::Paren(_)) | (Lexeme::Backtick, Within::Backtick(_)) => {
                next.separated().then(|ended| Walked::Going(ended.closed()))
            }
            (Lexeme::Quote, Within::Quote(_)) => Walked::Going(next.closed()),
            (Lexeme::Quote, Within::Body(..)) => Walked::Going(next),
            (Lexeme::Quote, _) => {
                let begun = next.joined(Word::known("", Quoting::Quoted));
                let within = Within::Quote(Box::new(begun.frame.within));
                Walked::Going(Reading { frame: Frame { within, ..begun.frame }, ..begun })
            }
            (Lexeme::Substitution, _) => {
                let within = Within::Paren(Box::new(next.frame));
                Walked::Going(Reading::opened(within, opened, next.rest, next.assigned, next.read))
            }
            (Lexeme::Backtick, _) => {
                let within = Within::Backtick(Box::new(next.frame));
                Walked::Going(Reading::opened(within, opened, next.rest, next.assigned, next.read))
            }
            (Lexeme::Close | Lexeme::Unplain, _) => Unreadable::at(slice),
        }
    }

    fn closed(self) -> Reading<'text> {
        let Reading { rest, frame, assigned, read } = self;
        match frame.within {
            Within::Whole => Reading { rest, frame, assigned, read },
            Within::Quote(outer) => Reading { rest, frame: Frame { within: *outer, ..frame }, assigned, read },
            Within::Body(outer, after) => Reading { rest: after, frame: *outer, assigned, read },
            Within::Paren(outer) | Within::Backtick(outer) => {
                let text = frame.opened.get(..frame.opened.len() - rest.len()).unwrap_or_default();
                Reading { rest, frame: *outer, assigned, read }.joined(Word::expanded(text, None))
            }
        }
    }

    fn joined(self, next: Word) -> Reading<'text> {
        let word = match self.frame.word {
            Some(begun) => begun.joined(&next),
            None => next,
        };
        Reading { frame: Frame { word: Some(word), ..self.frame }, ..self }
    }

    fn aimed(self, target: Target) -> Reading<'text> {
        let ended = self.worded();
        Reading { frame: Frame { target: Some(target), ..ended.frame }, ..ended }
    }

    fn worded(self) -> Reading<'text> {
        let Reading { rest, frame, assigned, read } = self;
        let Frame { within, opened, words, word, target, awaited } = frame;
        let (argument, delimiter, left) = match (word, target) {
            (None, _) => (None, None, target),
            (Some(_file), Some(Target::File)) => (None, None, None),
            (Some(delimiter), Some(Target::Heredoc)) => (None, Some(delimiter), None),
            (Some(argument), None) => (Some(argument), None, None),
        };
        let given = argument.as_ref().and_then(Word::assigned);
        let ended = Frame {
            within,
            opened,
            words: words.into_iter().chain(argument).collect(),
            word: None,
            target: left,
            awaited: delimiter.into_iter().chain(awaited).collect(),
        };
        Reading { rest, frame: ended, assigned: assigned.into_iter().chain(given).collect(), read }
    }

    fn separated(self) -> Walked<Reading<'text>, Commands> {
        let Reading { rest, frame, assigned, read } = self.worded();
        let command: Vec<Word> = frame.words.into_iter().skip_while(|word| word.assigned().is_some()).collect();
        match command.first().filter(|word| word.keyword().is_some()) {
            Some(reserved) => Unreadable::at(&reserved.text),
            None => Walked::Going(Reading {
                rest,
                frame: Frame { words: Vec::new(), ..frame },
                assigned,
                read: read.into_iter().chain([command]).collect(),
            }),
        }
    }

    fn fed(self) -> Walked<Reading<'text>, Commands> {
        let Reading { rest, frame: mut outer, assigned, read } = self;
        let Some(delimiter) = outer.awaited.pop() else {
            return Walked::Going(Reading { rest, frame: outer, assigned, read });
        };
        let mut lines = Line::lexer(rest).spanned();
        let Some((_line, span)) = lines.find(|(line, _span)| *line == Ok(Line::Text(&delimiter.text))) else {
            return Unreadable::at(Unreadable::UNBODIED);
        };
        let [body, after] = [rest.get(..span.start), rest.get(span.end..)].map(Option::unwrap_or_default);
        Walked::Going(match delimiter.quoting {
            Quoting::Quoted => Reading { rest: after, frame: outer, assigned, read },
            Quoting::Plain => Reading::opened(Within::Body(Box::new(outer), after), body, body, assigned, read),
        })
    }
}
