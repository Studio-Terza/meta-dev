use std::vec;

use file_ports::Text;
use logos::{Lexer, Logos};
use number_ports::Count;
use pipeline::{Frontier, Walk, Walked};

use super::lexeme::{Counted, Here, Inside, Lexeme, Line};
use super::spelled::{Listing, Spelling};
use super::{Expanding, Part, Quoting, Reach, Simple, Unreadable, Word};

enum Lexing<'text> {
    Bare(Lexer<'text, Lexeme>),
    Inside(Lexer<'text, Inside>),
}

#[derive(Clone, Copy, Debug)]
struct Rest<'text>(&'text str);

impl<'text> From<&'text Text> for Rest<'text> {
    fn from(text: &'text Text) -> Rest<'text> {
        Rest(text.as_ref())
    }
}

impl<'text, Token: Logos<'text, Source = str>> From<&Lexer<'text, Token>> for Rest<'text> {
    fn from(lexer: &Lexer<'text, Token>) -> Rest<'text> {
        Rest(lexer.source().get(lexer.span().end..).unwrap_or_default())
    }
}

impl<'text> Rest<'text> {
    fn until(self, after: Rest<'_>) -> Rest<'text> {
        Rest(self.0.get(..self.0.len().saturating_sub(after.0.len())).unwrap_or_default())
    }

    fn spelled(self, opening: &Text, after: Rest<'_>) -> Text {
        Text::new([opening.as_ref(), self.until(after).0].concat())
    }
}

impl<'text> Frontier for Reading<'text> {
    type Reached = Result<Enclosed<'text>, Unreadable>;

    fn stepped(self) -> Walked<Reading<'text>, Result<Enclosed<'text>, Unreadable>> {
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
    Grouped { words: Words, closer: Closer },
    Data(Data<'text>),
    Fed(Feeds<'text>, Count),
}

enum Moved<'text> {
    Stayed(Frame<'text>),
    Opened(Box<Waiting<'text>>, Frame<'text>),
    Closed(Result<Enclosed<'text>, Unreadable>),
}

struct Script<'text> {
    lexing: Lexing<'text>,
    words: Words,
    closer: Closer,
}

struct Feeds<'text> {
    closer: Closer,
    reach: Reach,
    rest: Rest<'text>,
    read: Vec<Simple>,
    pending: vec::IntoIter<Pending>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Closer {
    End,
    Paren,
    Backtick,
}

#[derive(Debug)]
pub(super) struct Enclosed<'text> {
    scripts: Vec<Vec<Simple>>,
    after: Rest<'text>,
}

#[derive(Debug)]
struct Arithmetic<'text> {
    text: Text,
    after: Rest<'text>,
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

#[derive(Debug)]
struct Ended {
    read: Vec<Simple>,
    pending: Vec<Pending>,
    reach: Reach,
}

impl From<Ended> for Words {
    fn from(Ended { read, pending, reach }: Ended) -> Words {
        Words { read, pending, reach, ..Words::default() }
    }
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
    delimiter: Text,
    strip: Strip,
    quoting: Quoting,
    owner: Count,
    fed: Fed,
}

#[derive(Debug)]
struct Bodied<'text> {
    text: Rest<'text>,
    after: Rest<'text>,
}

struct Scanning<'text, 'pending> {
    scan: Scan<'text>,
    lexer: Lexer<'text, Line>,
    text: Rest<'text>,
    awaited: &'pending Pending,
}

#[derive(Clone, Debug)]
struct Scan<'text> {
    line: Rest<'text>,
    seen: Seen,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Seen {
    Nothing,
    Tabs,
    Text(Text),
    Indented(Text),
}

struct Data<'text> {
    lexer: Lexer<'text, Here>,
    scripts: Vec<Vec<Simple>>,
    reach: Reach,
}

#[derive(strum::Display, Clone, Copy, Debug)]
enum Refused {
    #[strum(serialize = "\"")]
    Quote,
    #[strum(serialize = "a `$(` or backtick that is never closed")]
    Unclosed,
    #[strum(serialize = "a heredoc whose closing delimiter never comes")]
    Unbodied,
    #[strum(serialize = "a redirection with no target")]
    Unaimed,
    #[strum(serialize = "a `$((` that is never closed")]
    Uncounted,
}

impl From<Refused> for Unreadable {
    fn from(refused: Refused) -> Unreadable {
        Unreadable { span: Text::told(&refused) }
    }
}

impl From<&Text> for Unreadable {
    fn from(span: &Text) -> Unreadable {
        Unreadable { span: span.clone() }
    }
}

impl<'text> Reading<'text> {
    pub(super) fn simples(text: &'text Text, reach: Reach) -> Result<Vec<Simple>, Unreadable> {
        let first = Reading { frame: Frame::script(Rest::from(text), Closer::End, reach), waiting: Vec::new() };
        Walk::walked(first).map(|enclosed| enclosed.scripts.concat())
    }
}

impl<'text> Moved<'text> {
    fn going(read: Result<Words, Unreadable>, lexer: Lexer<'text, Lexeme>, closer: Closer) -> Moved<'text> {
        match read {
            Ok(words) => words.barely(lexer, closer),
            Err(unreadable) => Moved::Closed(Err(unreadable)),
        }
    }

    fn refused(unreadable: impl Into<Unreadable>) -> Moved<'text> {
        Moved::Closed(Err(unreadable.into()))
    }
}

impl<'text> Frame<'text> {
    fn script(text: Rest<'text>, closer: Closer, reach: Reach) -> Frame<'text> {
        let words = Words { reach, ..Words::default() };
        Frame::Script(Script { lexing: Lexing::Bare(Lexeme::lexer(text.0)), words, closer })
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
    fn resumed(self, enclosed: Enclosed<'text>) -> Frame<'text> {
        let Enclosed { scripts, after } = enclosed;
        match self {
            Waiting::Script(Script { lexing, words: before, closer }) => {
                let text = lexing.rest().spelled(&lexing.slice(), after);
                let lexer = match lexing {
                    Lexing::Bare(_) => Lexing::Bare(Lexeme::lexer(after.0)),
                    Lexing::Inside(_) => Lexing::Inside(Inside::lexer(after.0)),
                };
                let parted = before.part(&text, Quoting::Plain, Expanding::Expanded, Some(Part::Opaque));
                let words = Words { simple: parted.simple.scripted(&scripts), ..parted };
                Frame::Script(Script { lexing: lexer, words, closer })
            }
            Waiting::Grouped { words: before, closer } => {
                let grouped = Simple { scripts, ..Simple::default() };
                let read = before.read.into_iter().chain([grouped]).collect();
                let lexing = Lexing::Bare(Lexeme::lexer(after.0));
                Frame::Script(Script { lexing, words: Words { read, ..before }, closer })
            }
            Waiting::Data(Data { lexer: _opened, scripts: before, reach }) => {
                let held = before.into_iter().chain(scripts).collect();
                Frame::Data(Data { lexer: Here::lexer(after.0), scripts: held, reach })
            }
            Waiting::Fed(feeds, owner) => {
                let read = feeds.read.into_iter().enumerate();
                let fed =
                    read.map(|(at, simple)| if Count::new(at) == owner { simple.scripted(&scripts) } else { simple });
                Frame::Feeding(Feeds { read: fed.collect(), ..feeds })
            }
        }
    }
}

impl<'text> Lexing<'text> {
    fn rest(&self) -> Rest<'text> {
        match self {
            Lexing::Bare(lexer) => Rest::from(lexer),
            Lexing::Inside(lexer) => Rest::from(lexer),
        }
    }

    fn slice(&self) -> Text {
        Text::from(match self {
            Lexing::Bare(lexer) => lexer.slice(),
            Lexing::Inside(lexer) => lexer.slice(),
        })
    }
}

impl<'text> Script<'text> {
    fn step(self) -> Moved<'text> {
        let Script { lexing, words, closer } = self;
        match lexing {
            Lexing::Bare(mut lexer) => match lexer.next() {
                Some(Ok(lexeme)) => words.bare(lexeme, lexer, closer),
                Some(Err(())) => Moved::refused(&Text::from(lexer.slice())),
                None => match closer {
                    Closer::End => words.finished(Rest::from(&lexer)),
                    Closer::Paren | Closer::Backtick => Moved::refused(Refused::Unclosed),
                },
            },
            Lexing::Inside(mut lexer) => match lexer.next() {
                Some(Ok(inside)) => words.inside(inside, lexer, closer),
                Some(Err(())) => Moved::refused(&Text::from(lexer.slice())),
                None => Moved::refused(Refused::Quote),
            },
        }
    }
}

impl<'text> Arithmetic<'text> {
    fn read(opening: &Text, rest: Rest<'text>) -> Result<Arithmetic<'text>, Unreadable> {
        let mut lexer = Counted::lexer(rest.0);
        let closed = lexer.by_ref().find(|counted| *counted == Ok(Counted::Closed));
        let _closed = closed.ok_or(Refused::Uncounted)?;
        let after = Rest::from(&lexer);
        Ok(Arithmetic { text: rest.spelled(opening, after), after })
    }
}

impl Words {
    fn bare(self, lexeme: Lexeme, lexer: Lexer<'_, Lexeme>, closer: Closer) -> Moved<'_> {
        let slice = Text::from(lexer.slice());
        match lexeme {
            Lexeme::Blank | Lexeme::Duplicate => self.worded().barely(lexer, closer),
            Lexeme::Separator => Moved::going(self.ended().map(Words::from), lexer, closer),
            Lexeme::Newline => match self.ended() {
                Ok(Ended { read, pending: awaited, reach }) => {
                    let (rest, pending) = (Rest::from(&lexer), awaited.into_iter());
                    Moved::Stayed(Frame::Feeding(Feeds { closer, reach, rest, read, pending }))
                }
                Err(unreadable) => Moved::refused(unreadable),
            },
            Lexeme::Input => self.worded().redirected(Redirect::Input, lexer, closer),
            Lexeme::Output => self.worded().redirected(Redirect::Output, lexer, closer),
            Lexeme::Heredoc => self.worded().redirected(Redirect::Heredoc(Strip::Kept), lexer, closer),
            Lexeme::Stripped => self.worded().redirected(Redirect::Heredoc(Strip::Tabs), lexer, closer),
            Lexeme::Quote => {
                let quoted = self.part(&Text::default(), Quoting::Quoted, Expanding::Literal, None);
                quoted.inwardly(lexer.morph(), closer)
            }
            Lexeme::Quoted(text) => {
                let part = Some(Part::Text(text.clone()));
                self.part(&text, Quoting::Quoted, Expanding::Literal, part).barely(lexer, closer)
            }
            Lexeme::Variable(name) => {
                let part = Some(Part::Variable(name));
                self.part(&slice, Quoting::Plain, Expanding::Expanded, part).barely(lexer, closer)
            }
            Lexeme::Opaque => {
                self.part(&slice, Quoting::Plain, Expanding::Expanded, Some(Part::Opaque)).barely(lexer, closer)
            }
            Lexeme::Literal(text) => {
                let globbed = text.as_ref().contains(['*', '?', '[']);
                let expanding = if globbed { Expanding::Expanded } else { Expanding::Literal };
                let part = if globbed { Part::Opaque } else { Part::Text(text.clone()) };
                self.part(&text, Quoting::Plain, expanding, Some(part)).barely(lexer, closer)
            }
            Lexeme::Tilde(text) => {
                let part = if self.word.is_none() { Part::Opaque } else { Part::Text(text.clone()) };
                self.part(&text, Quoting::Plain, Expanding::Literal, Some(part)).barely(lexer, closer)
            }
            Lexeme::Substitution => self.opened(Lexing::Bare(lexer), closer, Closer::Paren),
            Lexeme::Backtick => match closer {
                Closer::Backtick => self.finished(Rest::from(&lexer)),
                Closer::End | Closer::Paren => self.opened(Lexing::Bare(lexer), closer, Closer::Backtick),
            },
            Lexeme::Close => match closer {
                Closer::Paren => self.finished(Rest::from(&lexer)),
                Closer::End | Closer::Backtick => Moved::refused(&slice),
            },
            Lexeme::Group => match self.reach {
                Reach::Compound => {
                    let child = Frame::script(Rest::from(&lexer), Closer::Paren, self.reach);
                    let words = Words { simple: Simple::default(), ..self.worded() };
                    Moved::Opened(Box::new(Waiting::Grouped { words, closer }), child)
                }
                Reach::Plain => Moved::refused(&slice),
            },
            Lexeme::Process => match self.reach {
                Reach::Compound => self.opened(Lexing::Bare(lexer), closer, Closer::Paren),
                Reach::Plain => Moved::refused(&slice),
            },
            Lexeme::Background => match self.reach {
                Reach::Compound => Moved::going(self.ended().map(Words::from), lexer, closer),
                Reach::Plain => Moved::refused(&slice),
            },
            Lexeme::Arithmetic => match self.reach {
                Reach::Compound => match Arithmetic::read(&slice, Rest::from(&lexer)) {
                    Ok(Arithmetic { text, after }) => self
                        .part(&text, Quoting::Plain, Expanding::Expanded, Some(Part::Opaque))
                        .barely(Lexeme::lexer(after.0), closer),
                    Err(unreadable) => Moved::refused(unreadable),
                },
                Reach::Plain => Moved::refused(&slice),
            },
            Lexeme::HereString => match self.reach {
                Reach::Compound => self.worded().redirected(Redirect::Input, lexer, closer),
                Reach::Plain => Moved::refused(&slice),
            },
            Lexeme::Unplain => Moved::refused(&slice),
        }
    }

    fn inside(self, inside: Inside, lexer: Lexer<'_, Inside>, closer: Closer) -> Moved<'_> {
        let slice = Text::from(lexer.slice());
        match inside {
            Inside::End => self.barely(lexer.morph(), closer),
            Inside::Text(text) => {
                let part = Some(Part::Text(text.clone()));
                self.part(&text, Quoting::Quoted, Expanding::Literal, part).inwardly(lexer, closer)
            }
            Inside::Variable(name) => {
                let part = Some(Part::Variable(name));
                self.part(&slice, Quoting::Quoted, Expanding::Expanded, part).inwardly(lexer, closer)
            }
            Inside::Opaque => {
                self.part(&slice, Quoting::Quoted, Expanding::Expanded, Some(Part::Opaque)).inwardly(lexer, closer)
            }
            Inside::Substitution => self.opened(Lexing::Inside(lexer), closer, Closer::Paren),
            Inside::Backtick => self.opened(Lexing::Inside(lexer), closer, Closer::Backtick),
            Inside::Arithmetic => match self.reach {
                Reach::Compound => match Arithmetic::read(&slice, Rest::from(&lexer)) {
                    Ok(Arithmetic { text, after }) => self
                        .part(&text, Quoting::Quoted, Expanding::Expanded, Some(Part::Opaque))
                        .inwardly(Inside::lexer(after.0), closer),
                    Err(unreadable) => Moved::refused(unreadable),
                },
                Reach::Plain => Moved::refused(&slice),
            },
            Inside::Unplain => Moved::refused(&slice),
        }
    }

    fn barely(self, lexer: Lexer<'_, Lexeme>, closer: Closer) -> Moved<'_> {
        Moved::Stayed(Frame::Script(Script { lexing: Lexing::Bare(lexer), words: self, closer }))
    }

    fn inwardly(self, lexer: Lexer<'_, Inside>, closer: Closer) -> Moved<'_> {
        Moved::Stayed(Frame::Script(Script { lexing: Lexing::Inside(lexer), words: self, closer }))
    }

    fn opened(self, lexing: Lexing<'_>, closer: Closer, inner: Closer) -> Moved<'_> {
        let child = Frame::script(lexing.rest(), inner, self.reach);
        Moved::Opened(Box::new(Waiting::Script(Script { lexing, words: self, closer })), child)
    }

    fn part(self, text: &Text, quoting: Quoting, expanding: Expanding, part: Option<Part>) -> Words {
        let begun = self.word.unwrap_or_default();
        Words { word: Some(begun.extended(text, quoting, expanding, part)), ..self }
    }

    fn redirected(self, redirect: Redirect, lexer: Lexer<'_, Lexeme>, closer: Closer) -> Moved<'_> {
        match self.redirect {
            Some(_pending) => Moved::refused(&Text::from(lexer.slice())),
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
                    owner: Count::of(&read),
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

    fn ended(self) -> Result<Ended, Unreadable> {
        let Words { read, simple, redirect, pending, reach, .. } = self.worded();
        redirect.map_or(Ok(()), |_pending| Err(Refused::Unaimed))?;
        let keyword = simple.head().and_then(Word::keyword).map(Unreadable::from);
        let unkeyed = match (reach, keyword) {
            (_, None) => Ok(simple),
            (Reach::Compound, Some(_keyword)) => Ok(simple.unkeyed()),
            (Reach::Plain, Some(unreadable)) => Err(unreadable),
        }?;
        Ok(Ended { read: read.into_iter().chain([unkeyed]).collect(), pending, reach })
    }

    fn finished(self, after: Rest<'_>) -> Moved<'_> {
        match self.ended() {
            Ok(ended) if ended.pending.is_empty() => Moved::Closed(Ok(Enclosed { scripts: vec![ended.read], after })),
            Ok(_unbodied) => Moved::refused(Refused::Unbodied),
            Err(unreadable) => Moved::refused(unreadable),
        }
    }
}

impl<'text> Feeds<'text> {
    fn step(self) -> Moved<'text> {
        let Feeds { closer, reach, rest, read, mut pending } = self;
        match pending.next() {
            None => Words { read, reach, ..Words::default() }.barely(Lexeme::lexer(rest.0), closer),
            Some(awaited) => match Bodied::read(rest, &awaited) {
                None => Moved::refused(Refused::Unbodied),
                Some(body) => {
                    let feeds = Feeds { closer, reach, rest: body.after, read, pending };
                    let child = match (awaited.fed, awaited.quoting) {
                        (Fed::Script, Quoting::Plain | Quoting::Quoted) => {
                            Some(Frame::script(body.text, Closer::End, reach))
                        }
                        (Fed::Data, Quoting::Plain) => {
                            Some(Frame::Data(Data { lexer: Here::lexer(body.text.0), scripts: Vec::new(), reach }))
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
    fn read(text: Rest<'text>, awaited: &Pending) -> Option<Bodied<'text>> {
        let first = Scan { line: text, seen: Seen::Nothing };
        Walk::walked(Scanning { scan: first, lexer: Line::lexer(text.0), text, awaited })
    }
}

impl<'text> Frontier for Scanning<'text, '_> {
    type Reached = Option<Bodied<'text>>;

    fn stepped(self) -> Walked<Self, Option<Bodied<'text>>> {
        let Scanning { scan, mut lexer, text, awaited } = self;
        let read = lexer.next();
        let after = Rest::from(&lexer);
        let going = |next| Walked::Going(Scanning { scan: next, lexer, text, awaited });
        match read {
            Some(Ok(Line::Tabs)) => going(Scan { seen: scan.seen.tabbed(), ..scan }),
            Some(Ok(Line::Text(said))) => going(Scan { seen: scan.seen.texted(said), ..scan }),
            Some(Ok(Line::End)) => match scan.ends(awaited) {
                Some(_delimiter) => Walked::Reached(Some(Bodied { text: text.until(scan.line), after })),
                None => going(Scan { line: after, seen: Seen::Nothing }),
            },
            Some(Err(())) => going(scan),
            None => {
                let unended = Some(scan).filter(|last| !last.line.0.is_empty() && last.ends(awaited).is_some());
                Walked::Reached(unended.map(|last| Bodied { text: text.until(last.line), after }))
            }
        }
    }
}

impl Scan<'_> {
    fn ends(&self, awaited: &Pending) -> Option<Text> {
        let line = match (&self.seen, awaited.strip) {
            (Seen::Nothing, Strip::Tabs | Strip::Kept) | (Seen::Tabs, Strip::Tabs) => Some(Text::default()),
            (Seen::Text(text), Strip::Tabs | Strip::Kept) | (Seen::Indented(text), Strip::Tabs) => Some(text.clone()),
            (Seen::Tabs | Seen::Indented(_), Strip::Kept) => None,
        };
        line.filter(|read| *read == awaited.delimiter)
    }
}

impl Seen {
    fn tabbed(self) -> Seen {
        match self {
            Seen::Nothing => Seen::Tabs,
            Seen::Tabs | Seen::Text(_) | Seen::Indented(_) => self,
        }
    }

    fn texted(self, text: Text) -> Seen {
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
            None => Moved::Closed(Ok(Enclosed { scripts, after: Rest::from(&lexer) })),
            Some(Ok(Here::Text)) => Moved::Stayed(Frame::Data(Data { lexer, scripts, reach })),
            Some(Ok(Here::Substitution)) => Data { lexer, scripts, reach }.enclosing(Closer::Paren),
            Some(Ok(Here::Backtick)) => Data { lexer, scripts, reach }.enclosing(Closer::Backtick),
            Some(Ok(Here::Unplain) | Err(())) => Moved::refused(&Text::from(lexer.slice())),
        }
    }

    fn enclosing(self, closer: Closer) -> Moved<'text> {
        let (rest, reach) = (Rest::from(&self.lexer), self.reach);
        Moved::Opened(Box::new(Waiting::Data(self)), Frame::script(rest, closer, reach))
    }
}

impl Simple {
    fn scripted(self, scripts: &[Vec<Simple>]) -> Simple {
        Simple { scripts: self.scripts.into_iter().chain(scripts.iter().cloned()).collect(), ..self }
    }

    fn head(&self) -> Option<&Word> {
        self.words.iter().find(|word| Spelling::of(&word.text) != Some(Spelling::Assignment))
    }

    fn unkeyed(self) -> Simple {
        let listing = self.head().and_then(Word::keyword).and_then(Listing::of);
        let words = match listing {
            Some(Listing::Listed) => Vec::new(),
            None => self.words.into_iter().skip_while(|word| word.keyword().is_some()).collect(),
        };
        Simple { words, ..self }
    }

    fn fed(&self) -> Fed {
        let shelled = self.head().and_then(|word| Spelling::of(&word.text)) == Some(Spelling::Shell);
        if shelled { Fed::Script } else { Fed::Data }
    }
}

impl Word {
    fn keyword(&self) -> Option<&Text> {
        let plain = self.quoting == Quoting::Plain && Spelling::of(&self.text) == Some(Spelling::Keyword);
        plain.then_some(&self.text)
    }

    fn extended(self, text: &Text, quoting: Quoting, expanding: Expanding, part: Option<Part>) -> Word {
        Word {
            text: Text::new([self.text.as_ref(), text.as_ref()].concat()),
            quoting: self.quoting.max(quoting),
            expanding: self.expanding.max(expanding),
            parts: self.parts.into_iter().chain(part).collect(),
        }
    }
}
