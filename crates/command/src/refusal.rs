use file_ports::Location;
use grammar::shell::{Unreadable, Word};

use crate::spelled::Sink;

#[derive(json_derive::Ours, serde::Serialize, strum::Display, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Refusal {
    #[strum(serialize = "Refused: this is not a plain command, so the harness cannot read it and would stall waiting \
                         for permission; below is where it stopped. Run plain commands only: words, literal \
                         arguments, quotes, $NAME, pipes and ; && ||, with `$(...)`, backticks and heredocs holding \
                         only such commands; no loops, conditionals, subshells, functions, arrays or arithmetic. \
                         Unroll the work into separate plain calls.")]
    Unreadable(Unreadable),
    #[strum(serialize = "Refused: the program below deletes targets the command does not spell out (a variable, a \
                         glob, command output, or what xargs or find hands it), so the harness stalls the call. List \
                         the targets first, then delete them by literal paths.")]
    Unlisted(Word),
    #[strum(serialize = "Refused: the program below is an interpreter, and what it does cannot be read from the \
                         command. Change files only with the Edit or Write tools, inspect them with plain commands \
                         such as cat, grep, ls and git, and run what a script holds as plain commands of its own.")]
    Interpreted(Word),
    #[strum(serialize = "Refused: the program below starts a session of its own, and a session runs under a \
                         wall-time cap it is given at spawn. Spawn it through design: design session --for <span \
                         such as 1h30m> --brief <file appended to the system prompt> (--fresh | --resume) <session \
                         id> <what to do>.")]
    Untimed(Word),
    #[strum(serialize = "Refused: the program below edits a file in place. Edit files only with the Edit or Write \
                         tools.")]
    Edited(Word),
    #[strum(serialize = "Refused: a shell write or move at the path below, which is not spelled as an absolute path \
                         under the temp folder, /private/tmp or its other name /tmp. Write output there by its full \
                         path, change files with the Edit or Write tools, and move a tracked file with `git mv`.")]
    Wrote(Word),
    #[strum(serialize = "Refused: agents do not merge. Mark the pull request ready with `gh pr ready <number>`, and \
                         the reconciler merges it once its checks are green on the first attempt.")]
    Merged,
}

impl Refusal {
    const TEMP: [&'static str; 2] = ["/private/tmp", "/tmp"];

    pub(crate) fn writing(path: &Word) -> Option<Refusal> {
        let place = path.place().map(|typed| typed.normalized());
        let under = |temp: &&str| place.as_ref().is_some_and(|at| at.under(&Location::from(*temp)).is_some());
        let harmless = path.read::<Sink>().is_some() || Refusal::TEMP.iter().any(under);
        (!harmless).then(|| Refusal::Wrote(path.clone()))
    }
}
