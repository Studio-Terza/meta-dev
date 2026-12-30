use logos::Logos;

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
#[logos(subpattern at = r"([^/\x00]*/)*")]
pub(crate) enum Program {
    #[regex(r"(?&at)(rm|rmdir)")]
    Deletes,
    #[regex(r"(?&at)find")]
    Finds,
    #[regex(r"(?&at)xargs")]
    Feeds,
    #[regex(r"(?&at)(env|exec|nohup|nice|timeout)")]
    Wraps,
    #[regex(r"(?&at)(python[0-9.]*|node|ruby|perl|bash|sh|zsh|dash|ksh)")]
    #[token("eval")]
    #[token("source")]
    #[token(".")]
    Interprets,
    #[regex(r"(?&at)claude")]
    Converses,
    #[regex(r"(?&at)g?sed")]
    Streams,
    #[regex(r"(?&at)(tee|mv)")]
    Writes,
    #[regex(r"(?&at)gh")]
    Asks,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Setting {
    #[regex(r"-[^\x00]*", allow_greedy = true)]
    Flag,
    #[regex(r"[A-Za-z_][A-Za-z0-9_]*=[^\x00]*", allow_greedy = true)]
    #[regex(r"[0-9.]+[smhd]?")]
    #[regex(r"[{}%@]+")]
    Value,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Finding {
    #[token("-delete")]
    Deletes,
    #[token("-exec")]
    #[token("-execdir")]
    #[token("-ok")]
    #[token("-okdir")]
    Runs,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Streaming {
    #[regex(r"-[A-Za-z]*i[^\x00]*|--in-place[^\x00]*", allow_greedy = true)]
    InPlace,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asking {
    #[token("pr")]
    Pull,
    #[token("merge")]
    Merge,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sink {
    #[token("/dev/null")]
    Nowhere,
}
