use logos::Logos;

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lexeme<'text> {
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
    #[regex(r"'[^']*'", |lexer| lexer.slice().get(1..lexer.slice().len() - 1))]
    #[regex(r"\$'(\\(.|\n)|[^'\\])*'", |lexer| lexer.slice().get(2..lexer.slice().len() - 1))]
    #[regex(r"\\[^\n]", |lexer| lexer.slice().get(1..))]
    Quoted(&'text str),
    #[regex(r"\$[A-Za-z_][A-Za-z0-9_]*", |lexer| lexer.slice().get(1..))]
    #[regex(r"\$\{[A-Za-z_][A-Za-z0-9_]*\}", |lexer| lexer.slice().get(2..lexer.slice().len() - 1))]
    Variable(&'text str),
    #[regex(r"\$\{(#[A-Za-z_][A-Za-z0-9_]*|[A-Za-z_][A-Za-z0-9_]*[^}A-Za-z0-9_$`(][^}$`(]*)\}", |lexer| lexer.slice())]
    #[regex(r"\$[0-9@*#?$!-]", |lexer| lexer.slice())]
    Opaque(&'text str),
    #[regex(r#"[^ \t\n;&|()<>'"`$\\#~][^ \t\n;&|()<>'"`$\\]*"#, |lexer| lexer.slice())]
    #[token("$", |lexer| lexer.slice())]
    Literal(&'text str),
    #[regex(r#"~[^ \t\n;&|()<>'"`$\\]*"#, |lexer| lexer.slice())]
    Tilde(&'text str),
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

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Inside<'text> {
    #[token("\"")]
    End,
    #[regex(r"\\(.|\n)", |lexer| lexer.slice().get(1..))]
    #[regex(r#"[^"\\$`]+"#, |lexer| lexer.slice())]
    #[token("$", |lexer| lexer.slice())]
    Text(&'text str),
    #[regex(r"\$[A-Za-z_][A-Za-z0-9_]*", |lexer| lexer.slice().get(1..))]
    #[regex(r"\$\{[A-Za-z_][A-Za-z0-9_]*\}", |lexer| lexer.slice().get(2..lexer.slice().len() - 1))]
    Variable(&'text str),
    #[regex(r"\$\{(#[A-Za-z_][A-Za-z0-9_]*|[A-Za-z_][A-Za-z0-9_]*[^}A-Za-z0-9_$`(][^}$`(]*)\}", |lexer| lexer.slice())]
    #[regex(r"\$[0-9@*#?$!-]", |lexer| lexer.slice())]
    Opaque(&'text str),
    #[token("$(")]
    Substitution,
    #[token("`")]
    Backtick,
    #[token("$((")]
    Arithmetic,
    #[token("${")]
    Unplain,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Counted {
    #[regex(r"[^)]+")]
    #[token(")")]
    Counting,
    #[token("))")]
    Closed,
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
    #[regex(r"[A-Za-z_][A-Za-z0-9_]*", |lexer| lexer.slice())]
    Name(&'text str),
    #[regex(r"(?s)=.*", |lexer| lexer.slice().get("=".len()..), allow_greedy = true)]
    Value(&'text str),
}
