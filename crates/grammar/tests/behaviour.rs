#![deny(clippy::wildcard_enum_match_arm)]

use std::num::NonZeroU32;
use std::process::ExitCode;

use grammar::Grammar;
use grammar::bare::Bare;
use grammar::bound::{Bound, Envelope};
use grammar::detail::{Cited, Delivery};
use grammar::git::{Worktree, Worktrees};
use grammar::github::{Remote, Slug};
use grammar::lines::{Fields, KeptLines, Lines};
use grammar::memory::{Citations, Memory};
use grammar::notice::{TaskFile, TaskNotice};
use grammar::prose::Prose;
use grammar::report::{AgentReport, BranchName, Cause, Ended, JobLink, Target as ReportTarget};
use grammar::repository::SpecTrailer;
use grammar::served::Served;
use grammar::shell::{Plain, Ran, Reach, Target, Unreadable};
use grammar::span::Span;
use grammar::spec_line::SpecLine;
use grammar::stamp::{Short, Stamp};
use grammar::test_log::TestLine;
use test_failure::{Drawn, Failed, Passed};

test_failure::round_trips! {
    read SpecLine => "spec: ([a-z0-9-]{1,8}#D[1-9][0-9]{0,5}( \\(part\\))?(, [a-z0-9-]{1,8}#D[1-9][0-9]{0,5}( \\(part\\))?){0,3})?";
    read Cited => "[a-z0-9-]{1,12}#D[1-9][0-9]{0,8}";
    read BranchName => "[a-z0-9][a-z0-9-]{0,8}(/[a-z0-9][a-z0-9-]{0,8}){1,3}";
}

#[test]
fn a_run_reads_its_verb_from_all_it_spoke_or_else_from_the_first_word_of_it() -> Result<ExitCode, Failed> {
    let verbed = |line: &str| match Plain::read(line, Reach::Plain) {
        Ok(plain) => plain.ran().first().and_then(Ran::verbed::<NonZeroU32>),
        Err(_unreadable) => None,
    };
    Passed::all([
        Passed::equal(&verbed("git 5"), &NonZeroU32::new(5)),
        Passed::equal(&verbed("git 7 now"), &NonZeroU32::new(7)),
        Passed::equal(&verbed("git now 7"), &None),
        Passed::equal(&verbed("git"), &None),
    ])
}

#[test]
fn a_cited_project_is_lowercase_letters_digits_and_hyphens() -> Result<ExitCode, Failed> {
    let names = Drawn::of("[a-z0-9-]{1,12}");
    let misnames = Drawn::of("[a-z0-9-]{0,4}[A-Z #_.][a-z0-9-]{0,4}|");
    Passed::always(&Drawn::of((names, misnames, Drawn::<NonZeroU32>::any())), |(named, misnamed, detail)| {
        let cited = |project: &str| Cited::new(project, detail, Delivery::Complete).is_some();
        Passed::equal(&[cited(&named), cited(&misnamed)], &[true, false])
    })
}

#[test]
fn a_spec_line_renders_the_details_it_was_built_from() -> Result<ExitCode, Failed> {
    Passed::always(&Drawn::of((Drawn::of("[a-z0-9-]{1,12}"), Drawn::<NonZeroU32>::any())), |(project, detail)| {
        let cited = Cited::new(&project, detail, Delivery::Partial);
        let line = SpecLine::new(cited.into_iter().collect());
        Passed::equal(&line.to_string(), &format!("spec: {project}#D{detail} (part)"))
    })
}

#[derive(Debug, serde::Deserialize)]
struct Texts {
    bare: Vec<String>,
    cited: Vec<String>,
    spans: Vec<String>,
    bounds: Vec<String>,
    envelopes: Vec<String>,
    spec_lines: Vec<String>,
    lines: Vec<String>,
    notices: Vec<String>,
    stems: Vec<String>,
    served: Vec<String>,
    shell: Vec<String>,
    logs: Vec<String>,
    trailers: Vec<String>,
    slugs: Vec<String>,
    remotes: Vec<String>,
    memories: Vec<String>,
    citations: Vec<String>,
    stamps: Vec<String>,
    shorts: Vec<String>,
    worktrees: Vec<String>,
    prose: Vec<String>,
    reports: Vec<String>,
    links: Vec<String>,
}

#[derive(Debug)]
struct Said;

impl Said {
    fn plain(plain: &Plain) -> String {
        let spoken: Vec<String> = plain.ran().iter().map(Said::ran).collect();
        let pushed: Vec<String> = plain.pushes().iter().map(|pushed| pushed.made(|at| format!("{at:?}"))).collect();
        let branched: Vec<String> = plain
            .branched()
            .iter()
            .map(|branched| branched.made(|at| format!("{} {at:?}", branched.branch())))
            .collect();
        let edits: Vec<String> =
            plain.edits().iter().map(|edited| edited.made(|edit, at| format!("{edit:?} {at:?}"))).collect();
        let named: Vec<&str> = plain.named().iter().map(Target::text).collect();
        plain.ending(|ended| {
            format!(
                "{spoken:?} {pushed:?} {branched:?} {edits:?} {named:?} {ended:?} {:?} {:?} {:?}",
                plain.unruled().len(),
                plain.interpreted().len(),
                plain.merges().len()
            )
        })
    }

    fn ran(ran: &Ran) -> String {
        format!("{} {:?}", ran.program(), ran.shown())
    }

    fn worktree(worktree: &Worktree<'_>) -> String {
        worktree.made(|path, head, branch| format!("{path} {head:?} {:?}", branch.map(|named| named.to_string())))
    }

    fn report(report: &AgentReport<'_>) -> String {
        report.made(|ended, target, head| {
            let named = match target {
                ReportTarget::Pull(pull) => format!("pull {pull}"),
                ReportTarget::Branch(branch) => format!("branch {branch}"),
            };
            let blocked = match ended {
                Ended::Done => String::from("done"),
                Ended::Blocked(Cause::Infrastructure) => String::from("blocked on infrastructure"),
                Ended::Blocked(Cause::Design(function)) => format!("blocked on {:?}", function.segments()),
                Ended::Blocked(Cause::Question(cited)) => format!("blocked asking {cited}"),
            };
            format!("{named} {head} {blocked}")
        })
    }
}

#[derive(Debug)]
struct Lexed<'texts>(&'static str, &'texts [String]);

impl Lexed<'_> {
    fn shown(&self, read: impl Fn(&str) -> String) -> impl Iterator<Item = String> {
        self.1.iter().map(move |text| format!("{} {text:?}: {}", self.0, read(text)))
    }
}

#[test]
fn every_grammar_reads_its_fixture_texts_as_the_golden_says() -> Result<ExitCode, Failed> {
    let texts: Texts = test_failure::cases!("tests/texts.toml")?;
    let shown: Vec<String> = Lexed("bare", &texts.bare)
        .shown(|text| format!("{:?}", Bare::read(text).map(|_bare| text)))
        .chain(Lexed("cited", &texts.cited).shown(|text| {
            let each: Vec<String> = Cited::each(text).iter().map(ToString::to_string).collect();
            format!("{each:?}")
        }))
        .chain(Lexed("bound", &texts.bounds).shown(|text| format!("{:?}", Bound::read(text))))
        .chain(Lexed("envelope", &texts.envelopes).shown(|text| format!("{:?}", Envelope::read(text))))
        .chain(Lexed("span", &texts.spans).shown(|text| format!("{:?}", Span::read(text).map(Span::timeout))))
        .chain(Lexed("spec line", &texts.spec_lines).shown(|text| {
            let cited =
                SpecLine::read(text).map(|line| line.cited().iter().map(ToString::to_string).collect::<Vec<_>>());
            format!("{cited:?}")
        }))
        .chain(Lexed("lines", &texts.lines).shown(|text| {
            let lines: Vec<String> = Lines::from(text).into_iter().collect();
            let kept: Vec<String> = KeptLines::from(text).into_iter().collect();
            let fields: Vec<Vec<String>> =
                lines.iter().map(|line| Fields::from(line.as_str()).as_ref().to_vec()).collect();
            format!("{lines:?} {kept:?} {fields:?}")
        }))
        .chain(
            Lexed("notice", &texts.notices)
                .shown(|text| format!("{:?}", TaskNotice::read(text).map(|notice| notice.made(str::to_owned)))),
        )
        .chain(Lexed("stem", &texts.stems).shown(|text| format!("{:?}", TaskFile::read(text).map(|file| file.ids()))))
        .chain(Lexed("served", &texts.served).shown(|text| format!("{:?}", Served::read(text))))
        .chain(Lexed("shell", &texts.shell).shown(|text| format!("{:?}", Plain::read(text, Reach::Plain))))
        .chain(Lexed("compound", &texts.shell).shown(|text| format!("{:?}", Plain::read(text, Reach::Compound))))
        .chain(Lexed("line", &texts.logs).shown(|text| format!("{:?}", TestLine::read(text))))
        .chain(Lexed("trailers", &texts.trailers).shown(|text| {
            let each: Vec<String> =
                SpecTrailer::each(text).iter().flat_map(SpecTrailer::cited).map(|cited| cited.to_string()).collect();
            format!("{each:?} {:?}", SpecTrailer::read(text))
        }))
        .chain(
            Lexed("slug", &texts.slugs)
                .shown(|text| format!("{:?}", Slug::read(text).map(|slug| (slug.owner, slug.name)))),
        )
        .chain(Lexed("remote", &texts.remotes).shown(|text| format!("{:?}", Remote::read(text))))
        .chain(Lexed("memory", &texts.memories).shown(|text| format!("{:?}", Memory::read(text))))
        .chain(Lexed("citations", &texts.citations).shown(|text| format!("{:?}", Citations::read(text))))
        .chain(Lexed("stamp", &texts.stamps).shown(|text| format!("{:?}", Stamp::read(text).map(|stamp| stamp.day))))
        .chain(Lexed("short", &texts.shorts).shown(|text| format!("{:?}", Short::read(text).map(|short| short.head))))
        .chain(
            Lexed("verb", &texts.served)
                .shown(|text| format!("{:?}", Served::read(text).map(|served| served.verb().to_owned()))),
        )
        .chain(Lexed("plain parts", &texts.shell).shown(|text| {
            let read = Plain::read(text, Reach::Plain);
            format!("{:?}", read.as_ref().map(Said::plain).map_err(Unreadable::span))
        }))
        .chain(Lexed("worktrees", &texts.worktrees).shown(|text| {
            let listed: Vec<String> = Worktrees::from(text).listed().iter().map(Said::worktree).collect();
            format!("{listed:?}")
        }))
        .chain(Lexed("prose", &texts.prose).shown(|text| {
            let read = Prose::from(text);
            let brief = [1, 5, 20].map(|than| read.shorter(than).is_some());
            format!("{brief:?} {:?}", read.made(str::to_owned))
        }))
        .chain(
            Lexed("report", &texts.reports)
                .shown(|text| format!("{:?}", AgentReport::read(text).as_ref().map(Said::report))),
        )
        .chain(
            Lexed("link", &texts.links)
                .shown(|text| format!("{:?}", JobLink::read(text).map(|linked| linked.made(|job| job.to_string())))),
        )
        .collect();
    test_failure::golden!("tests/lexed.txt").checked(shown.join("\n"))
}
