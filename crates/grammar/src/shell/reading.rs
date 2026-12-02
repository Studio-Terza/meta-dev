use std::ops::ControlFlow;
use std::vec;

use logos::{Lexer, Logos};
use pipeline::{Frontier, Walk, Walked};

use super::lexeme::{Here, Inside, Lexeme, Line};
use super::spelled::Spelling;
use super::{Expanding, Part, Quoting, Simple, Unreadable, Word};

enum Lexing<'text> {
    Bare(Lexer<'text, Lexeme<'text>>),
    Inside(Lexer<'text, Inside<'text>>),
}

impl<'text> Frontier for Reading<'text> {
    type Reached = Result<Enclosed, Unreadable>;

    fn stepped(self) -> Walked<Reading<'text>, Result<Enclosed, Unreadable>> {
        let Reading { frame, mut waiting } = self;
        match frame.step() {
            Moved::Stayed(next) => Walked::Going(Reading { frame: next, waiting }),
            Moved::Opened(parent, child) => {
                Walked::Going(Reading { frame: child, waiting: waiting.into_iter().chain([*parent]).collect() })
            }
            Moved::Closed(Ok(enclosed)) => match waiting.pop() {
                Some(parent) => Walked::Going(Reading { frame: parent.resumed(enclosed), waiting }),
                None => Walked::Reached(Ok(enclosed)),
            },
            Moved::Closed(Err(unreadable)) => Walked::Reached(Err(unreadable)),
        }
    }
}

pub(super) struct Reading<'text> {
    frame: Frame<'text>,
    waiting: Vec<Waiting<'text>>,
}

enum Frame<'text> {
    Script(Script<'text>),
    Data(Data<'text>),
    Feeding(Feeds<'text>),
}

enum Waiting<'text> {
    Script(Script<'text>),
    Data(Data<'text>),
    Fed(Feeds<'text>, usize),
}

enum Moved<'text> {
    Stayed(Frame<'text>),
    Opened(Box<Waiting<'text>>, Frame<'text>),
    Closed(Result<Enclosed, Unreadable>),
}

struct Script<'text> {
    lexing: Lexing<'text>,
    words: Words,
    closer: Closer,
}

struct Feeds<'text> {
    lexer: Lexer<'text, Lexeme<'text>>,
    closer: Closer,
    rest: &'text str,
    read: Vec<Simple>,
    length: usize,
    pending: vec::IntoIter<Pending>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Closer {
    End,
    Paren,
    Backtick,
}

#[derive(Debug)]
pub(super) struct Enclosed {
    scripts: Vec<Vec<Simple>>,
    length: usize,
}

#[derive(Debug, Default)]
struct Words {
    read: Vec<Simple>,
    simple: Simple,
    word: Option<Word>,
    redirect: Option<Redirect>,
    pending: Vec<Pending>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Redirect {
    Input,
    Output,
    Heredoc(Strip),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Strip {
    Tabs,
    Kept,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fed {
    Script,
    Data,
}

#[derive(Debug)]
struct Pending {
    delimiter: String,
    strip: Strip,
    quoting: Quoting,
    owner: usize,
    fed: Fed,
}

#[derive(Debug)]
struct Bodied<'text> {
    text: &'text str,
    length: usize,
}

#[derive(Clone, Copy, Debug)]
struct Scan<'text> {
    start: usize,
    seen: Seen<'text>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen<'text> {
    Nothing,
    Tabs,
    Text(&'text str),
    Indented(&'text str),
}

struct Data<'text> {
    lexer: Lexer<'text, Here>,
    scripts: Vec<Vec<Simple>>,
}

impl<'text> Reading<'text> {
    pub(super) fn simples(text: &'text str) -> Result<Vec<Simple>, Unreadable> {
        let first = Reading { frame: Frame::script(text, Closer::End), waiting: Vec::new() };
        Walk::walked(first).map(|enclosed| enclosed.scripts.concat())
    }
}

impl<'text> Frame<'text> {
    fn script(text: &'text str, closer: Closer) -> Frame<'text> {
        Frame::Script(Script { lexing: Lexing::Bare(Lexeme::lexer(text)), words: Words::default(), closer })
    }

    fn step(self) -> Moved<'text> {
        match self {
            Frame::Script(script) => script.step(),
            Frame::Data(data) => data.step(),
            Frame::Feeding(feeds) => feeds.step(),
        }
    }
}

impl<'text> Waiting<'text> {
    fn resumed(self, enclosed: Enclosed) -> Frame<'text> {
        match self {
            Waiting::Script(Script { lexing: Lexing::Bare(mut lexer), words: before, closer }) => {
                let words = before.substituted(&mut lexer, &enclosed);
                Frame::Script(Script { lexing: Lexing::Bare(lexer), words, closer })
            }
            Waiting::Script(Script { lexing: Lexing::Inside(mut lexer), words: before, closer }) => {
                let words = before.substituted(&mut lexer, &enclosed);
                Frame::Script(Script { lexing: Lexing::Inside(lexer), words, closer })
            }
            Waiting::Data(Data { mut lexer, scripts }) => {
                lexer.bump(enclosed.length);
                Frame::Data(Data { lexer, scripts: scripts.into_iter().chain(enclosed.scripts).collect() })
            }
            Waiting::Fed(feeds, owner) => {
                let read = feeds.read.into_iter().enumerate();
                let fed =
                    read.map(|(at, simple)| if at == owner { simple.scripted(&enclosed.scripts) } else { simple });
                Frame::Feeding(Feeds { read: fed.collect(), ..feeds })
            }
        }
    }
}

impl<'text> Lexing<'text> {
    fn rest(&self) -> &'text str {
        match self {
            Lexing::Bare(lexer) => lexer.source().get(lexer.span().end..).unwrap_or_default(),
            Lexing::Inside(lexer) => lexer.source().get(lexer.span().end..).unwrap_or_default(),
        }
    }
}

impl<'text> Script<'text> {
    fn step(self) -> Moved<'text> {
        let Script { lexing, words, closer } = self;
        match lexing {
            Lexing::Bare(mut lexer) => match lexer.next() {
                Some(Ok(lexeme)) => words.bare(lexeme, lexer, closer),
                Some(Err(())) => Words::refused(lexer.slice()),
                None => match closer {
                    Closer::End => words.finished(lexer.source().len()),
                    Closer::Paren | Closer::Backtick => Words::refused(Words::UNCLOSED),
                },
            },
            Lexing::Inside(mut lexer) => match lexer.next() {
                Some(Ok(inside)) => words.inside(inside, lexer, closer),
                Some(Err(())) => Words::refused(lexer.slice()),
                None => Words::refused(Words::QUOTE),
            },
        }
    }
}

impl Words {
    const QUOTE: &'static str = "\"";
    const UNCLOSED: &'static str = "a `$(` or backtick that is never closed";
    const UNBODIED: &'static str = "a heredoc whose closing delimiter never comes";
    const UNAIMED: &'static str = "a redirection with no target";
    const GLOBS: [char; 3] = ['*', '?', '['];

    fn refused<'text>(span: &str) -> Moved<'text> {
        Moved::Closed(Err(Unreadable { span: span.to_owned() }))
    }

    fn bare<'text>(self, lexeme: Lexeme<'text>, lexer: Lexer<'text, Lexeme<'text>>, closer: Closer) -> Moved<'text> {
        let slice = lexer.slice();
        match lexeme {
            Lexeme::Blank | Lexeme::Duplicate => self.worded().barely(lexer, closer),
            Lexeme::Separator => match self.worded().separated() {
                Ok(separated) => separated.barely(lexer, closer),
                Err(unreadable) => Moved::Closed(Err(unreadable)),
            },
            Lexeme::Newline => match self.worded().separated() {
                Ok(Words { read, pending: awaited, .. }) => {
                    let rest = lexer.source().get(lexer.span().end..).unwrap_or_default();
                    let pending = awaited.into_iter();
                    Moved::Stayed(Frame::Feeding(Feeds { lexer, closer, rest, read, length: 0, pending }))
                }
                Err(unreadable) => Moved::Closed(Err(unreadable)),
            },
            Lexeme::Input => self.worded().redirected(Redirect::Input, lexer, closer),
            Lexeme::Output => self.worded().redirected(Redirect::Output, lexer, closer),
            Lexeme::Heredoc => self.worded().redirected(Redirect::Heredoc(Strip::Kept), lexer, closer),
            Lexeme::Stripped => self.worded().redirected(Redirect::Heredoc(Strip::Tabs), lexer, closer),
            Lexeme::Quote => self.part("", Quoting::Quoted, Expanding::Literal, None).inwardly(lexer.morph(), closer),
            Lexeme::Quoted(text) => self
                .part(text, Quoting::Quoted, Expanding::Literal, Some(Part::Text(text.to_owned())))
                .barely(lexer, closer),
            Lexeme::Variable(name) => {
                let part = Some(Part::Variable(name.to_owned()));
                self.part(slice, Quoting::Plain, Expanding::Expanded, part).barely(lexer, closer)
            }
            Lexeme::Opaque(text) => {
                self.part(text, Quoting::Plain, Expanding::Expanded, Some(Part::Opaque)).barely(lexer, closer)
            }
            Lexeme::Literal(text) => {
                let globbed = text.contains(Words::GLOBS);
                let expanding = if globbed { Expanding::Expanded } else { Expanding::Literal };
                let part = if globbed { Part::Opaque } else { Part::Text(text.to_owned()) };
                self.part(text, Quoting::Plain, expanding, Some(part)).barely(lexer, closer)
            }
            Lexeme::Tilde(text) => {
                let part = if self.word.is_none() { Part::Opaque } else { Part::Text(text.to_owned()) };
                self.part(text, Quoting::Plain, Expanding::Literal, Some(part)).barely(lexer, closer)
            }
            Lexeme::Substitution => self.opened(Lexing::Bare(lexer), closer, Closer::Paren),
            Lexeme::Backtick => match closer {
                Closer::Backtick => self.finished(lexer.span().end),
                Closer::End | Closer::Paren => self.opened(Lexing::Bare(lexer), closer, Closer::Backtick),
            },
            Lexeme::Close => match closer {
                Closer::Paren => self.finished(lexer.span().end),
                Closer::End | Closer::Backtick => Words::refused(slice),
            },
            Lexeme::Unplain => Words::refused(slice),
        }
    }

    fn inside<'text>(self, inside: Inside<'text>, lexer: Lexer<'text, Inside<'text>>, closer: Closer) -> Moved<'text> {
        let slice = lexer.slice();
        match inside {
            Inside::End => self.barely(lexer.morph(), closer),
            Inside::Text(text) => {
                let part = Some(Part::Text(text.to_owned()));
                self.part(text, Quoting::Quoted, Expanding::Literal, part).inwardly(lexer, closer)
            }
            Inside::Variable(name) => {
                let part = Some(Part::Variable(name.to_owned()));
                self.part(slice, Quoting::Quoted, Expanding::Expanded, part).inwardly(lexer, closer)
            }
            Inside::Opaque(text) => {
                self.part(text, Quoting::Quoted, Expanding::Expanded, Some(Part::Opaque)).inwardly(lexer, closer)
            }
            Inside::Substitution => self.opened(Lexing::Inside(lexer), closer, Closer::Paren),
            Inside::Backtick => self.opened(Lexing::Inside(lexer), closer, Closer::Backtick),
            Inside::Unplain => Words::refused(slice),
        }
    }

    fn barely<'text>(self, lexer: Lexer<'text, Lexeme<'text>>, closer: Closer) -> Moved<'text> {
        Moved::Stayed(Frame::Script(Script { lexing: Lexing::Bare(lexer), words: self, closer }))
    }

    fn inwardly<'text>(self, lexer: Lexer<'text, Inside<'text>>, closer: Closer) -> Moved<'text> {
        Moved::Stayed(Frame::Script(Script { lexing: Lexing::Inside(lexer), words: self, closer }))
    }

    fn opened(self, lexing: Lexing<'_>, closer: Closer, inner: Closer) -> Moved<'_> {
        let child = Frame::script(lexing.rest(), inner);
        Moved::Opened(Box::new(Waiting::Script(Script { lexing, words: self, closer })), child)
    }

    fn substituted<'text, Token: Logos<'text, Source = str>>(
        self,
        lexer: &mut Lexer<'text, Token>,
        enclosed: &Enclosed,
    ) -> Words {
        let opened = lexer.span().start;
        let start = lexer.span().end;
        lexer.bump(enclosed.length);
        let text = lexer.source().get(opened..start + enclosed.length).unwrap_or_default();
        let parted = self.part(text, Quoting::Plain, Expanding::Expanded, Some(Part::Opaque));
        Words { simple: parted.simple.scripted(&enclosed.scripts), ..parted }
    }

    fn part(self, text: &str, quoting: Quoting, expanding: Expanding, part: Option<Part>) -> Words {
        let begun = self.word.unwrap_or_default();
        Words { word: Some(begun.extended(text, quoting, expanding, part)), ..self }
    }

    fn redirected<'text>(self, redirect: Redirect, lexer: Lexer<'text, Lexeme<'text>>, closer: Closer) -> Moved<'text> {
        match self.redirect {
            Some(_pending) => Words::refused(lexer.slice()),
            None => Words { redirect: Some(redirect), ..self }.barely(lexer, closer),
        }
    }

    fn worded(self) -> Words {
        let Words { read, simple, word, redirect, pending } = self;
        match (word, redirect) {
            (None, _) => Words { read, simple, word: None, redirect, pending },
            (Some(_input), Some(Redirect::Input)) => Words { read, simple, word: None, redirect: None, pending },
            (Some(target), Some(Redirect::Output)) => {
                let written = simple.written.into_iter().chain([target]).collect();
                Words { read, simple: Simple { written, ..simple }, word: None, redirect: None, pending }
            }
            (Some(delimiter), Some(Redirect::Heredoc(strip))) => {
                let awaited = Pending {
                    delimiter: delimiter.text,
                    strip,
                    quoting: delimiter.quoting,
                    owner: read.len(),
                    fed: simple.fed(),
                };
                Words {
                    read,
                    simple,
                    word: None,
                    redirect: None,
                    pending: pending.into_iter().chain([awaited]).collect(),
                }
            }
            (Some(argument), None) => {
                let words = simple.words.into_iter().chain([argument]).collect();
                Words { read, simple: Simple { words, ..simple }, word: None, redirect: None, pending }
            }
        }
    }

    fn separated(self) -> Result<Words, Unreadable> {
        let Words { read, simple, word, redirect, pending } = self;
        let unaimed = redirect.map(|_pending| Unreadable { span: Words::UNAIMED.to_owned() });
        let keyword = simple
            .head()
            .filter(|head| head.quoting == Quoting::Plain && Spelling::of(&head.text) == Some(Spelling::Keyword))
            .map(|head| Unreadable { span: head.text.clone() });
        unaimed.or(keyword).map_or(Ok(()), Err)?;
        let kept = read.into_iter().chain([simple]).collect();
        Ok(Words { read: kept, simple: Simple::default(), word, redirect: None, pending })
    }

    fn finished<'text>(self, length: usize) -> Moved<'text> {
        match self.worded().separated() {
            Ok(words) if words.pending.is_empty() => Moved::Closed(Ok(Enclosed { scripts: vec![words.read], length })),
            Ok(_unbodied) => Words::refused(Words::UNBODIED),
            Err(unreadable) => Moved::Closed(Err(unreadable)),
        }
    }
}

impl<'text> Feeds<'text> {
    fn step(self) -> Moved<'text> {
        let Feeds { mut lexer, closer, rest, read, length, mut pending } = self;
        match pending.next() {
            None => {
                lexer.bump(length);
                Words { read, ..Words::default() }.barely(lexer, closer)
            }
            Some(awaited) => match Bodied::read(rest.get(length..).unwrap_or_default(), &awaited) {
                None => Words::refused(Words::UNBODIED),
                Some(body) => {
                    let feeds = Feeds { lexer, closer, rest, read, length: length + body.length, pending };
                    let child = match (awaited.fed, awaited.quoting) {
                        (Fed::Script, Quoting::Plain | Quoting::Quoted) => Some(Frame::script(body.text, Closer::End)),
                        (Fed::Data, Quoting::Plain) => {
                            Some(Frame::Data(Data { lexer: Here::lexer(body.text), scripts: Vec::new() }))
                        }
                        (Fed::Data, Quoting::Quoted) => None,
                    };
                    match child {
                        Some(frame) => Moved::Opened(Box::new(Waiting::Fed(feeds, awaited.owner)), frame),
                        None => Moved::Stayed(Frame::Feeding(feeds)),
                    }
                }
            },
        }
    }
}

impl<'text> Bodied<'text> {
    fn read(text: &'text str, awaited: &Pending) -> Option<Bodied<'text>> {
        let first = Scan { start: 0, seen: Seen::Nothing };
        let walked = Line::lexer(text).spanned().try_fold(first, |scan, (line, span)| match line {
            Ok(Line::Tabs) => ControlFlow::Continue(Scan { seen: scan.seen.tabbed(), ..scan }),
            Ok(Line::Text(read)) => ControlFlow::Continue(Scan { seen: scan.seen.texted(read), ..scan }),
            Ok(Line::End) => match scan.ends(awaited) {
                Some(_delimiter) => {
                    ControlFlow::Break(Bodied { text: text.get(..scan.start).unwrap_or_default(), length: span.end })
                }
                None => ControlFlow::Continue(Scan { start: span.end, seen: Seen::Nothing }),
            },
            Err(()) => ControlFlow::Continue(scan),
        });
        match walked {
            ControlFlow::Break(bodied) => Some(bodied),
            ControlFlow::Continue(last) => Some(&last)
                .filter(|unended| unended.start < text.len())
                .and_then(|unended| unended.ends(awaited))
                .map(|_delimiter| Bodied { text: text.get(..last.start).unwrap_or_default(), length: text.len() }),
        }
    }
}

impl Scan<'_> {
    fn ends(&self, awaited: &Pending) -> Option<&str> {
        let line = match (self.seen, awaited.strip) {
            (Seen::Nothing, Strip::Tabs | Strip::Kept) | (Seen::Tabs, Strip::Tabs) => Some(""),
            (Seen::Text(text), Strip::Tabs | Strip::Kept) | (Seen::Indented(text), Strip::Tabs) => Some(text),
            (Seen::Tabs | Seen::Indented(_), Strip::Kept) => None,
        };
        line.filter(|read| *read == awaited.delimiter)
    }
}

impl<'text> Seen<'text> {
    fn tabbed(self) -> Seen<'text> {
        match self {
            Seen::Nothing => Seen::Tabs,
            Seen::Tabs | Seen::Text(_) | Seen::Indented(_) => self,
        }
    }

    fn texted(self, text: &'text str) -> Seen<'text> {
        match self {
            Seen::Nothing => Seen::Text(text),
            Seen::Tabs => Seen::Indented(text),
            Seen::Text(_) | Seen::Indented(_) => self,
        }
    }
}

impl<'text> Data<'text> {
    fn step(self) -> Moved<'text> {
        let Data { mut lexer, scripts } = self;
        match lexer.next() {
            None => Moved::Closed(Ok(Enclosed { scripts, length: lexer.source().len() })),
            Some(Ok(Here::Text)) => Moved::Stayed(Frame::Data(Data { lexer, scripts })),
            Some(Ok(Here::Substitution)) => Data { lexer, scripts }.enclosing(Closer::Paren),
            Some(Ok(Here::Backtick)) => Data { lexer, scripts }.enclosing(Closer::Backtick),
            Some(Ok(Here::Unplain) | Err(())) => Words::refused(lexer.slice()),
        }
    }

    fn enclosing(self, closer: Closer) -> Moved<'text> {
        let rest = self.lexer.source().get(self.lexer.span().end..).unwrap_or_default();
        Moved::Opened(Box::new(Waiting::Data(self)), Frame::script(rest, closer))
    }
}

impl Simple {
    fn scripted(self, scripts: &[Vec<Simple>]) -> Simple {
        Simple { scripts: self.scripts.into_iter().chain(scripts.iter().cloned()).collect(), ..self }
    }

    fn head(&self) -> Option<&Word> {
        self.words.iter().find(|word| Spelling::of(&word.text) != Some(Spelling::Assignment))
    }

    fn fed(&self) -> Fed {
        let shelled = self.head().and_then(|word| Spelling::of(&word.text)) == Some(Spelling::Shell);
        if shelled { Fed::Script } else { Fed::Data }
    }
}

impl Word {
    fn extended(self, text: &str, quoting: Quoting, expanding: Expanding, part: Option<Part>) -> Word {
        Word {
            text: [self.text.as_str(), text].concat(),
            quoting: self.quoting.max(quoting),
            expanding: self.expanding.max(expanding),
            parts: self.parts.into_iter().chain(part).collect(),
        }
    }
}
