use logos::Logos;

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
#[logos(subpattern at = r"([^/\x00]*/)*")]
pub(crate) enum Program {
    #[regex(r"(?&at)(rm|rmdir)")]
    Deletes,
    #[regex(r"(?&at)(python[0-9.]*|node|ruby|perl|bash|sh|zsh|dash|ksh|claude)")]
    #[token("eval")]
    #[token("source")]
    #[token(".")]
    Runs,
}
