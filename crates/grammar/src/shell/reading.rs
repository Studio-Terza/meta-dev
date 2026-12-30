use std::vec;

use logos::{Lexer, Logos, SpannedIter};
use pipeline::{Frontier, Walk, Walked};

use super::lexeme::{Counted, Here, Inside, Lexeme, Line};
use super::spelled::{Listing, Spelling};
use super::{Commands, Expanding, Part, Quoting, Reach, Simple, Unreadable, Word};
use crate::Whole;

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
    Grouped { lexer: Lexer<'text, Lexeme<'text>>, words: Words, closer: Closer },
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
    reach: Reach,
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
    scripts: Vec<Commands>,
    length: usize,
}

#[derive(Debug, Default)]
struct Words {
    read: Vec<Simple>,
    simple: Simple,
    word: Option<Word>,
    redirect: Option<Redirect>,
    pending: Vec<Pending>,
    reach: Reach,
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

struct Scanning<'text, 'pending> {
    scan: Scan<'text>,
    rest: SpannedIter<'text, Line<'text>>,
    text: &'text str,
    awaited: &'pending Pending,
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
    scripts: Vec<Commands>,
    reach: Reach,
}

impl<'text> Reading<'text> {
    pub(super) fn commands(text: &'text str, reach: Reach) -> Result<Commands, Unreadable> {
        let first = Reading { frame: Frame::script(text, Closer::End, reach), waiting: Vec::new() };
        let enclosed = Walk::walked(first)?;
        Ok(Commands(enclosed.scripts.into_iter().flat_map(|script| script.0).collect()))
    }
}

impl<'text> Moved<'text> {
    fn going(read: Result<Words, Unreadable>, lexer: Lexer<'text, Lexeme<'text>>, closer: Closer) -> Moved<'text> {
        match read {
            Ok(words) => words.barely(lexer, closer),
            Err(unreadable) => Moved::Closed(Err(unreadable)),
        }
    }
}

impl<'text> Frame<'text> {
    fn script(text: &'text str, closer: Closer, reach: Reach) -> Frame<'text> {
        let words = Words { reach, ..Words::default() };
        Frame::Script(Script { lexing: Lexing::Bare(Lexeme::lexer(text)), words, closer })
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
            Waiting::Grouped { mut lexer, words: before, closer } => {
                lexer.bump(enclosed.length);
                let grouped = Simple { scripts: enclosed.scripts, ..Simple::default() };
                let read = before.read.into_iter().chain([grouped]).collect();
                Frame::Script(Script { lexing: Lexing::Bare(lexer), words: Words { read, ..before }, closer })
            }
            Waiting::Data(Data { mut lexer, scripts: before, reach }) => {
                lexer.bump(enclosed.length);
                let scripts = before.into_iter().chain(enclosed.scripts).collect();
                Frame::Data(Data { lexer, scripts, reach })
            }
            Waiting::Fed(feeds, owner) => {
                let read = feeds.read.into_iter().enumerate();
                let fed = read.map(|(at, simple)| if at == owner { simple.enclosing(&enclosed) } else { simple });
                Frame::Feeding(Feeds { read: fed.collect(), ..feeds })
            }
        }
    }
}

impl<'text> Lexing<'text> {
    fn opening(&self, inner: Closer, reach: Reach) -> Frame<'text> {
        let (source, read) = match self {
            Lexing::Bare(lexer) => (lexer.source(), lexer.span().end),
            Lexing::Inside(lexer) => (lexer.source(), lexer.span().end),
        };
        Frame::script(source.get(read..).unwrap_or_default(), inner, reach)
    }
}

impl Enclosed {
    fn of(read: Words, length: usize) -> Result<Enclosed, Unreadable> {
        let words = read.worded().separated()?;
        let bodied = words.pending.is_empty().then(|| Enclosed { scripts: vec![Commands(words.read)], length });
        bodied.ok_or_else(|| Unreadable { span: Words::UNBODIED.to_owned() })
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
                    Closer::End => Moved::Closed(Enclosed::of(words, lexer.source().len())),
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
    const UNCOUNTED: &'static str = "a `$((` that is never closed";
    const GLOBS: [char; 3] = ['*', '?', '['];

    fn refused<'text>(span: &str) -> Moved<'text> {
        Moved::Closed(Err(Unreadable { span: span.to_owned() }))
    }

    fn bare<'text>(self, lexeme: Lexeme<'text>, lexer: Lexer<'text, Lexeme<'text>>, closer: Closer) -> Moved<'text> {
        let slice = lexer.slice();
        match lexeme {
            Lexeme::Blank | Lexeme::Duplicate => self.worded().barely(lexer, closer),
            Lexeme::Separator => Moved::going(self.worded().separated(), lexer, closer),
            Lexeme::Newline => match self.worded().separated() {
                Ok(Words { read, pending: awaited, reach, .. }) => {
                    let rest = lexer.source().get(lexer.span().end..).unwrap_or_default();
                    let pending = awaited.into_iter();
                    Moved::Stayed(Frame::Feeding(Feeds { lexer, closer, reach, rest, read, length: 0, pending }))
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
                Closer::Backtick => Moved::Closed(Enclosed::of(self, lexer.span().end)),
                Closer::End | Closer::Paren => self.opened(Lexing::Bare(lexer), closer, Closer::Backtick),
            },
            Lexeme::Close => match closer {
                Closer::Paren => Moved::Closed(Enclosed::of(self, lexer.span().end)),
                Closer::End | Closer::Backtick => Words::refused(slice),
            },
            Lexeme::Group => match self.reach {
                Reach::Compound => {
                    let rest = lexer.source().get(lexer.span().end..).unwrap_or_default();
                    let child = Frame::script(rest, Closer::Paren, self.reach);
                    let words = Words { simple: Simple::default(), ..self.worded() };
                    Moved::Opened(Box::new(Waiting::Grouped { lexer, words, closer }), child)
                }
                Reach::Plain => Words::refused(slice),
            },
            Lexeme::Process => match self.reach {
                Reach::Compound => self.opened(Lexing::Bare(lexer), closer, Closer::Paren),
                Reach::Plain => Words::refused(slice),
            },
            Lexeme::Background => match self.reach {
                Reach::Compound => Moved::going(self.worded().separated(), lexer, closer),
                Reach::Plain => Words::refused(slice),
            },
            Lexeme::Arithmetic => match self.reach {
                Reach::Compound => {
                    let mut counting = lexer;
                    Moved::going(self.counted(&mut counting, Quoting::Plain), counting, closer)
                }
                Reach::Plain => Words::refused(slice),
            },
            Lexeme::HereString => match self.reach {
                Reach::Compound => self.worded().redirected(Redirect::Input, lexer, closer),
                Reach::Plain => Words::refused(slice),
            },
            Lexeme::Unplain => Words::refused(slice),
        }
    }

    fn counted<'text, Token: Logos<'text, Source = str>>(
        self,
        lexer: &mut Lexer<'text, Token>,
        quoting: Quoting,
    ) -> Result<Words, Unreadable> {
        let rest = lexer.source().get(lexer.span().end..).unwrap_or_default();
        let closed = Counted::lexer(rest).spanned().find(|(counted, _span)| *counted == Ok(Counted::Closed));
        let (_closed, span) = closed.ok_or_else(|| Unreadable { span: Words::UNCOUNTED.to_owned() })?;
        let opened = lexer.span().start;
        lexer.bump(span.end);
        let text = lexer.source().get(opened..lexer.span().end).unwrap_or_default();
        Ok(self.part(text, quoting, Expanding::Expanded, Some(Part::Opaque)))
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
            Inside::Arithmetic => match self.reach {
                Reach::Compound => {
                    let mut counting = lexer;
                    match self.counted(&mut counting, Quoting::Quoted) {
                        Ok(counted) => counted.inwardly(counting, closer),
                        Err(unreadable) => Moved::Closed(Err(unreadable)),
                    }
                }
                Reach::Plain => Words::refused(slice),
            },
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
        let child = lexing.opening(inner, self.reach);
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
        Words { simple: parted.simple.enclosing(enclosed), ..parted }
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
        let Words { read, simple, word, redirect, pending, reach } = self;
        match (word, redirect) {
            (None, _) => Words { read, simple, word: None, redirect, pending, reach },
            (Some(_input), Some(Redirect::Input)) => Words { read, simple, word: None, redirect: None, pending, reach },
            (Some(target), Some(Redirect::Output)) => {
                let written = simple.written.into_iter().chain([target]).collect();
                Words { read, simple: Simple { written, ..simple }, word: None, redirect: None, pending, reach }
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
                    reach,
                }
            }
            (Some(argument), None) => {
                let words = simple.words.into_iter().chain([argument]).collect();
                Words { read, simple: Simple { words, ..simple }, word: None, redirect: None, pending, reach }
            }
        }
    }

    fn separated(self) -> Result<Words, Unreadable> {
        let Words { read, simple, word, redirect, pending, reach } = self;
        let unaimed = redirect.map(|_pending| Unreadable { span: Words::UNAIMED.to_owned() });
        unaimed.map_or(Ok(()), Err)?;
        let unkeyed = match (reach, simple.keyed()) {
            (_, None) => Ok(simple),
            (Reach::Compound, Some(_keyword)) => Ok(simple.unkeyed()),
            (Reach::Plain, Some(keyword)) => Err(keyword),
        }?;
        let kept = read.into_iter().chain([unkeyed]).collect();
        Ok(Words { read: kept, simple: Simple::default(), word, redirect: None, pending, reach })
    }
}

impl<'text> Feeds<'text> {
    fn step(self) -> Moved<'text> {
        let Feeds { mut lexer, closer, reach, rest, read, length, mut pending } = self;
        match pending.next() {
            None => {
                lexer.bump(length);
                Words { read, reach, ..Words::default() }.barely(lexer, closer)
            }
            Some(awaited) => match Bodied::read(rest.get(length..).unwrap_or_default(), &awaited) {
                None => Words::refused(Words::UNBODIED),
                Some(body) => {
                    let feeds = Feeds { lexer, closer, reach, rest, read, length: length + body.length, pending };
                    let child = match (awaited.fed, awaited.quoting) {
                        (Fed::Script, Quoting::Plain | Quoting::Quoted) => {
                            Some(Frame::script(body.text, Closer::End, reach))
                        }
                        (Fed::Data, Quoting::Plain) => {
                            Some(Frame::Data(Data { lexer: Here::lexer(body.text), scripts: Vec::new(), reach }))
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
        Walk::walked(Scanning { scan: first, rest: Line::lexer(text).spanned(), text, awaited })
    }
}

impl<'text> Frontier for Scanning<'text, '_> {
    type Reached = Option<Bodied<'text>>;

    fn stepped(self) -> Walked<Self, Option<Bodied<'text>>> {
        let Scanning { scan, mut rest, text, awaited } = self;
        let going = |next, left| Walked::Going(Scanning { scan: next, rest: left, text, awaited });
        let Some((line, span)) = rest.next() else {
            let unended = Some(scan).filter(|last| last.start < text.len() && last.ends(awaited).is_some());
            let bodied =
                unended.map(|last| Bodied { text: text.get(..last.start).unwrap_or_default(), length: text.len() });
            return Walked::Reached(bodied);
        };
        match line {
            Ok(Line::Tabs) => going(Scan { seen: scan.seen.tabbed(), ..scan }, rest),
            Ok(Line::Text(read)) => going(Scan { seen: scan.seen.texted(read), ..scan }, rest),
            Ok(Line::End) => match scan.ends(awaited) {
                Some(_delimiter) => {
                    let bodied = Bodied { text: text.get(..scan.start).unwrap_or_default(), length: span.end };
                    Walked::Reached(Some(bodied))
                }
                None => going(Scan { start: span.end, seen: Seen::Nothing }, rest),
            },
            Err(()) => going(scan, rest),
        }
    }
}

impl Scan<'_> {
    fn ends(self, awaited: &Pending) -> Option<Self> {
        let line = match (self.seen, awaited.strip) {
            (Seen::Nothing, Strip::Tabs | Strip::Kept) | (Seen::Tabs, Strip::Tabs) => Some(""),
            (Seen::Text(text), Strip::Tabs | Strip::Kept) | (Seen::Indented(text), Strip::Tabs) => Some(text),
            (Seen::Tabs | Seen::Indented(_), Strip::Kept) => None,
        };
        (line == Some(awaited.delimiter.as_str())).then_some(self)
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
        let Data { mut lexer, scripts, reach } = self;
        match lexer.next() {
            None => Moved::Closed(Ok(Enclosed { scripts, length: lexer.source().len() })),
            Some(Ok(Here::Text)) => Moved::Stayed(Frame::Data(Data { lexer, scripts, reach })),
            Some(Ok(Here::Substitution)) => Data { lexer, scripts, reach }.enclosing(Closer::Paren),
            Some(Ok(Here::Backtick)) => Data { lexer, scripts, reach }.enclosing(Closer::Backtick),
            Some(Ok(Here::Unplain) | Err(())) => Words::refused(lexer.slice()),
        }
    }

    fn enclosing(self, closer: Closer) -> Moved<'text> {
        let rest = self.lexer.source().get(self.lexer.span().end..).unwrap_or_default();
        let reach = self.reach;
        Moved::Opened(Box::new(Waiting::Data(self)), Frame::script(rest, closer, reach))
    }
}

impl Simple {
    fn enclosing(self, enclosed: &Enclosed) -> Simple {
        Simple { scripts: self.scripts.into_iter().chain(enclosed.scripts.iter().cloned()).collect(), ..self }
    }

    fn keyed(&self) -> Option<Unreadable> {
        let first = self.words.iter().find(|word| Spelling::of(&word.text) != Some(Spelling::Assignment))?;
        first.keyword().map(|_keyword| Unreadable { span: first.text.clone() })
    }

    fn unkeyed(self) -> Simple {
        let listing = self.keyed().and_then(|keyword| Listing::of(&keyword.span));
        let words = match listing {
            Some(Listing::Listed) => Vec::new(),
            None => self.words.into_iter().skip_while(|word| word.keyword().is_some()).collect(),
        };
        Simple { words, ..self }
    }

    fn fed(&self) -> Fed {
        let assigned = |spelling: &Option<Spelling>| *spelling == Some(Spelling::Assignment);
        match self.words.iter().map(|word| Spelling::of(&word.text)).find(|spelling| !assigned(spelling)) {
            Some(Some(Spelling::Shell)) => Fed::Script,
            Some(_) | None => Fed::Data,
        }
    }
}

impl Word {
    fn keyword(&self) -> Option<Spelling> {
        let spelling = Spelling::of(&self.text).filter(|spelling| *spelling == Spelling::Keyword);
        spelling.filter(|_keyword| self.quoting == Quoting::Plain)
    }

    fn extended(self, text: &str, quoting: Quoting, expanding: Expanding, part: Option<Part>) -> Word {
        Word {
            text: [self.text.as_str(), text].concat(),
            quoting: self.quoting.max(quoting),
            expanding: self.expanding.max(expanding),
            parts: self.parts.into_iter().chain(part).collect(),
        }
    }
}
