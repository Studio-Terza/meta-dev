use grammar::shell::{Unreadable, Word};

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
                         glob or command output), so the harness stalls the call. List the targets first, then \
                         delete them by literal paths.")]
    Unlisted(Word),
    #[strum(serialize = "Refused: the program below runs text that cannot be read from the command. Run what a \
                         script holds as plain commands of its own, change files with the Edit or Write tools, and \
                         start a session through design: design session --for <span such as 1h30m> --brief <file \
                         appended to the system prompt> (--fresh | --resume) <session id> <what to do>.")]
    Unread(Word),
}
