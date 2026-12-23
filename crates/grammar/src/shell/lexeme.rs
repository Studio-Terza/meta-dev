use file_ports::Text;
use logos::Logos;

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
pub(super) enum Lexeme {
    #[regex(r"[ \t]+")]
    #[token("\\\n")]
    #[regex(r"#[^\n]*", allow_greedy = true)]
    Blank,
    #[token(";")]
    #[token("&&")]
    #[token("||")]
    #[token("|")]
    Separator,
    #[token("\n")]
    Newline,
    #[regex(r"[0-9]*<")]
    Input,
    #[regex(r"[0-9]*(>|>>|>\||<>)")]
    #[token("&>")]
    #[token("&>>")]
    Output,
    #[regex(r"[0-9]*[<>]&([0-9]+-?|-)")]
    Duplicate,
    #[regex(r"[0-9]*<<")]
    Heredoc,
    #[regex(r"[0-9]*<<-")]
    Stripped,
    #[token("\"")]
    Quote,
    #[regex(r"'[^']*'", |lexer| lexer.slice().get(1..lexer.slice().len().saturating_sub(1)).map(Text::from))]
    #[regex(r"\$'(\\(.|\n)|[^'\\])*'", |lexer| lexer.slice().get(2..lexer.slice().len().saturating_sub(1)).map(Text::from))]
    #[regex(r"\\[^\n]", |lexer| lexer.slice().get(1..).map(Text::from))]
    Quoted(Text),
    #[regex(r"\$[A-Za-z_][A-Za-z0-9_]*", |lexer| lexer.slice().get(1..).map(Text::from))]
    #[regex(r"\$\{[A-Za-z_][A-Za-z0-9_]*\}", |lexer| lexer.slice().get(2..lexer.slice().len().saturating_sub(1)).map(Text::from))]
    Variable(Text),
    #[regex(r"\$\{(#[A-Za-z_][A-Za-z0-9_]*|[A-Za-z_][A-Za-z0-9_]*[^}A-Za-z0-9_$`(][^}$`(]*)\}")]
    #[regex(r"\$[0-9@*#?$!-]")]
    Opaque,
    #[regex(r#"[^ \t\n;&|()<>'"`$\\#~][^ \t\n;&|()<>'"`$\\]*"#, |lexer| Text::from(lexer.slice()))]
    #[token("$", |lexer| Text::from(lexer.slice()))]
    Literal(Text),
    #[regex(r#"~[^ \t\n;&|()<>'"`$\\]*"#, |lexer| Text::from(lexer.slice()))]
    Tilde(Text),
    #[token("$(")]
    Substitution,
    #[token("`")]
    Backtick,
    #[token(")")]
    Close,
    #[token("(")]
    Group,
    #[token("<(")]
    #[token(">(")]
    Process,
    #[token("&")]
    #[token("|&")]
    Background,
    #[token("$((")]
    Arithmetic,
    #[regex(r"[0-9]*<<<")]
    HereString,
    #[token("${")]
    #[token(";;")]
    Unplain,
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
pub(super) enum Inside {
    #[token("\"")]
    End,
    #[regex(r"\\(.|\n)", |lexer| lexer.slice().get(1..).map(Text::from))]
    #[regex(r#"[^"\\$`]+"#, |lexer| Text::from(lexer.slice()))]
    #[token("$", |lexer| Text::from(lexer.slice()))]
    Text(Text),
    #[regex(r"\$[A-Za-z_][A-Za-z0-9_]*", |lexer| lexer.slice().get(1..).map(Text::from))]
    #[regex(r"\$\{[A-Za-z_][A-Za-z0-9_]*\}", |lexer| lexer.slice().get(2..lexer.slice().len().saturating_sub(1)).map(Text::from))]
    Variable(Text),
    #[regex(r"\$\{(#[A-Za-z_][A-Za-z0-9_]*|[A-Za-z_][A-Za-z0-9_]*[^}A-Za-z0-9_$`(][^}$`(]*)\}")]
    #[regex(r"\$[0-9@*#?$!-]")]
    Opaque,
    #[token("$(")]
    Substitution,
    #[token("`")]
    Backtick,
    #[token("$((")]
    Arithmetic,
    #[token("${")]
    Unplain,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Here {
    #[regex(r"\\(.|\n)")]
    #[regex(r"[^\\$`]+")]
    #[token("$")]
    #[regex(r"\$[A-Za-z_][A-Za-z0-9_]*")]
    #[regex(r"\$\{[A-Za-z_][A-Za-z0-9_]*\}")]
    #[regex(r"\$\{(#[A-Za-z_][A-Za-z0-9_]*|[A-Za-z_][A-Za-z0-9_]*[^}A-Za-z0-9_$`(][^}$`(]*)\}")]
    #[regex(r"\$[0-9@*#?$!-]")]
    Text,
    #[token("$(")]
    Substitution,
    #[token("`")]
    Backtick,
    #[token("$((")]
    #[token("${")]
    Unplain,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Counted {
    #[regex(r"[^)]+")]
    #[token(")")]
    Counting,
    #[token("))")]
    Closed,
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
pub(super) enum Line {
    #[regex(r"\t+")]
    Tabs,
    #[regex(r"[^\t\n][^\n]*", |lexer| Text::from(lexer.slice()), allow_greedy = true)]
    Text(Text),
    #[token("\n")]
    End,
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
pub(super) enum Assigning {
    #[regex(r"[A-Za-z_][A-Za-z0-9_]*=", |lexer| lexer.slice().get(..lexer.slice().len().saturating_sub(1)).map(Text::from))]
    Name(Text),
}
