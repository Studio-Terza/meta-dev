use logos::Logos;

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lexeme<'text> {
    #[regex(r"[ \t]+")]
    #[token("\\\n")]
    #[regex(r"#[^\n]*", allow_greedy = true)]
    #[regex(r"[0-9]*[<>]&([0-9]+-?|-)")]
    Blank,
    #[token(";")]
    #[token("&&")]
    #[token("||")]
    #[token("|")]
    Separator,
    #[token("\n")]
    Newline,
    #[regex(r"[0-9]*(<|>|>>|>\||<>)")]
    #[token("&>")]
    #[token("&>>")]
    File,
    #[regex(r"[0-9]*<<-?")]
    Heredoc,
    #[token("\"")]
    Quote,
    #[regex(r"'[^']*'", |lexer| lexer.slice().get(1..lexer.slice().len() - 1))]
    #[regex(r"\$'(\\(.|\n)|[^'\\])*'", |lexer| lexer.slice().get(2..lexer.slice().len() - 1))]
    #[regex(r"\\[^\n]", |lexer| lexer.slice().get(1..))]
    Quoted(&'text str),
    #[regex(r"\$[A-Za-z_][A-Za-z0-9_]*", |lexer| lexer.slice().get(1..))]
    #[regex(r"\$\{[A-Za-z_][A-Za-z0-9_]*\}", |lexer| lexer.slice().get(2..lexer.slice().len() - 1))]
    Variable(&'text str),
    #[regex(r"\$\{(#[A-Za-z_][A-Za-z0-9_]*|[A-Za-z_][A-Za-z0-9_]*[^}A-Za-z0-9_$`(][^}$`(]*)\}")]
    #[regex(r"\$[0-9@*#?$!-]")]
    #[regex(r"[*?\[]")]
    Opaque,
    #[regex(r#"[^ \t\n;&|()<>'"`$\\*?\[#][^ \t\n;&|()<>'"`$\\*?\[]*"#, |lexer| lexer.slice())]
    #[token("$", |lexer| lexer.slice())]
    Literal(&'text str),
    #[token("$(")]
    Substitution,
    #[token("`")]
    Backtick,
    #[token(")")]
    Close,
    #[token("(")]
    #[token("<(")]
    #[token(">(")]
    #[token("&")]
    #[token("|&")]
    #[token("$((")]
    #[regex(r"[0-9]*<<<")]
    #[token("${")]
    #[token(";;")]
    Unplain,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Quoted<'text> {
    #[token("\"")]
    Quote,
    #[regex(r"\\(.|\n)", |lexer| lexer.slice().get(1..))]
    #[regex(r#"[^"\\$`]+"#, |lexer| lexer.slice())]
    #[token("$", |lexer| lexer.slice())]
    Text(&'text str),
    #[regex(r"\$[A-Za-z_][A-Za-z0-9_]*", |lexer| lexer.slice().get(1..))]
    #[regex(r"\$\{[A-Za-z_][A-Za-z0-9_]*\}", |lexer| lexer.slice().get(2..lexer.slice().len() - 1))]
    Variable(&'text str),
    #[regex(r"\$\{(#[A-Za-z_][A-Za-z0-9_]*|[A-Za-z_][A-Za-z0-9_]*[^}A-Za-z0-9_$`(][^}$`(]*)\}")]
    #[regex(r"\$[0-9@*#?$!-]")]
    Opaque,
    #[token("$(")]
    Substitution,
    #[token("`")]
    Backtick,
    #[token("$((")]
    #[token("${")]
    Unplain,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line<'text> {
    #[regex(r"\t+")]
    Tabs,
    #[regex(r"[^\t\n][^\n]*", |lexer| lexer.slice(), allow_greedy = true)]
    Text(&'text str),
    #[token("\n")]
    End,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Assigning<'text> {
    #[regex(r"[A-Za-z_][A-Za-z0-9_]*\+?", |lexer| lexer.slice())]
    Name(&'text str),
    #[regex(r"(?s)=.*", |lexer| lexer.slice().get("=".len()..), allow_greedy = true)]
    Value(&'text str),
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Keyword {
    #[token("for")]
    #[token("select")]
    #[token("while")]
    #[token("until")]
    #[token("if")]
    #[token("then")]
    #[token("elif")]
    #[token("else")]
    #[token("fi")]
    #[token("do")]
    #[token("done")]
    #[token("case")]
    #[token("esac")]
    #[token("function")]
    #[token("coproc")]
    #[token("time")]
    #[token("!")]
    #[token("{")]
    #[token("}")]
    #[token("[[")]
    #[token("]]")]
    Reserved,
}

impl<'text> From<Quoted<'text>> for Lexeme<'text> {
    fn from(quoted: Quoted<'text>) -> Lexeme<'text> {
        match quoted {
            Quoted::Quote => Lexeme::Quote,
            Quoted::Text(text) => Lexeme::Quoted(text),
            Quoted::Variable(name) => Lexeme::Variable(name),
            Quoted::Opaque => Lexeme::Opaque,
            Quoted::Substitution => Lexeme::Substitution,
            Quoted::Backtick => Lexeme::Backtick,
            Quoted::Unplain => Lexeme::Unplain,
        }
    }
}
