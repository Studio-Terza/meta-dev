use invariants::Ignore;

#[derive(strum::Display, Clone, Copy, Debug)]
pub enum Ignored {
    #[strum(
        serialize = "a model call that ran past its deadline or gave no list in the asked schema picks, files or quotes nothing, and recall counts it unread"
    )]
    Unreplied,
    #[strum(
        serialize = "a grown tree or index that cannot be written stays as it was, and the next stop files the same messages again"
    )]
    Ungrafted,
    #[strum(serialize = "a value that cannot be encoded as JSON is left out of the text it would have been in")]
    Unencoded,
    #[strum(serialize = "a task without an output file has nothing that could be quiet")]
    Unwritten,
    #[strum(serialize = "a memory file whose front matter does not read is listed by its file name alone")]
    Unfronted,
}

impl Ignore for Ignored {}
