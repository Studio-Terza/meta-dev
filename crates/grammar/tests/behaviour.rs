#![deny(clippy::wildcard_enum_match_arm)]

use std::process::ExitCode;

use grammar::Grammar;
use grammar::bare::Bare;
use grammar::bound::{Bound, Envelope};
use grammar::detail::Cited;
use grammar::git::{Worktree, Worktrees};
use grammar::github::{Remote, Slug};
use grammar::lines::{Fields, KeptLines, Lines};
use grammar::memory::{Citations, Memory};
use grammar::notice::{TaskFile, TaskNotice};
use grammar::prose::Prose;
use grammar::report::{AgentReport, Cause, Ended, JobLink, Target as ReportTarget};
use grammar::repository::SpecTrailer;
use grammar::served::Served;
use grammar::shell::{Plain, Ran, Reach, Target};
use grammar::span::Span;
use grammar::spec_line::SpecLine;
use grammar::stamp::{Short, Stamp};
use grammar::test_log::TestLine;
use test_failure::Failed;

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
        let pushed: Vec<String> = plain.pushes().iter().map(|pushed| format!("{:?}", pushed.directory())).collect();
        let branched: Vec<String> = plain
            .branched()
            .iter()
            .map(|branched| format!("{} {:?}", branched.branch(), branched.directory()))
            .collect();
        let edits: Vec<String> =
            plain.edits().iter().map(|edited| format!("{:?} {:?}", edited.edit(), edited.directory())).collect();
        let named: Vec<&str> = plain.named().iter().map(Target::text).collect();
        format!(
            "{spoken:?} {pushed:?} {branched:?} {edits:?} {named:?} {:?} {:?} {:?} {:?}",
            plain.ended(),
            plain.unruled().len(),
            plain.interpreted().len(),
            plain.merges().len()
        )
    }

    fn ran(ran: &Ran) -> String {
        format!("{} {:?}", ran.program(), ran.spoken())
    }

    fn worktree(worktree: &Worktree<'_>) -> String {
        format!("{} {:?} {:?}", worktree.path(), worktree.head(), worktree.branch().map(|named| named.to_string()))
    }

    fn report(report: &AgentReport<'_>) -> String {
        let named = match report.target() {
            ReportTarget::Pull(pull) => format!("pull {pull}"),
            ReportTarget::Branch(branch) => format!("branch {branch}"),
        };
        let blocked = match report.ended() {
            Ended::Done => String::from("done"),
            Ended::Blocked(Cause::Infrastructure) => String::from("blocked on infrastructure"),
            Ended::Blocked(Cause::Design(function)) => format!("blocked on {:?}", function.segments()),
            Ended::Blocked(Cause::Question(cited)) => format!("blocked asking {}", cited.detail()),
        };
        format!("{named} {} {blocked}", report.head())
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
            let each: Vec<String> = Cited::each(text)
                .iter()
                .map(|cited| format!("{} {} {:?}", cited.project(), cited.detail(), cited.delivery()))
                .collect();
            format!("{each:?}")
        }))
        .chain(Lexed("bound", &texts.bounds).shown(|text| format!("{:?}", Bound::read(text))))
        .chain(Lexed("envelope", &texts.envelopes).shown(|text| format!("{:?}", Envelope::read(text))))
        .chain(Lexed("span", &texts.spans).shown(|text| format!("{:?}", Span::read(text).map(Span::seconds))))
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
                .shown(|text| format!("{:?}", TaskNotice::read(text).map(|notice| notice.task()))),
        )
        .chain(Lexed("stem", &texts.stems).shown(|text| format!("{:?}", TaskFile::read(text).map(|file| file.ids()))))
        .chain(Lexed("served", &texts.served).shown(|text| format!("{:?}", Served::read(text))))
        .chain(Lexed("shell", &texts.shell).shown(|text| format!("{:?}", Plain::read(text, Reach::Plain))))
        .chain(Lexed("compound", &texts.shell).shown(|text| format!("{:?}", Plain::read(text, Reach::Compound))))
        .chain(Lexed("line", &texts.logs).shown(|text| format!("{:?}", TestLine::read(text))))
        .chain(Lexed("trailers", &texts.trailers).shown(|text| {
            let each: Vec<&str> = SpecTrailer::each(text).iter().map(SpecTrailer::value).collect();
            format!("{each:?} {:?}", SpecTrailer::read(text).map(|last| last.value()))
        }))
        .chain(
            Lexed("slug", &texts.slugs)
                .shown(|text| format!("{:?}", Slug::read(text).map(|slug| (slug.owner, slug.name)))),
        )
        .chain(
            Lexed("remote", &texts.remotes).shown(|text| {
                format!("{:?}", Remote::read(text).map(|remote| (remote.slug().owner, remote.slug().name)))
            }),
        )
        .chain(Lexed("memory", &texts.memories).shown(|text| format!("{:?}", Memory::read(text))))
        .chain(Lexed("citations", &texts.citations).shown(|text| format!("{:?}", Citations::read(text))))
        .chain(Lexed("stamp", &texts.stamps).shown(|text| format!("{:?}", Stamp::read(text).map(|stamp| stamp.day))))
        .chain(Lexed("short", &texts.shorts).shown(|text| format!("{:?}", Short::read(text).map(|short| short.head))))
        .chain(
            Lexed("verb", &texts.served)
                .shown(|text| format!("{:?}", Served::read(text).map(|served| served.verb().to_owned()))),
        )
        .chain(
            Lexed("plain parts", &texts.shell)
                .shown(|text| format!("{:?}", Plain::read(text, Reach::Plain).as_ref().map(Said::plain))),
        )
        .chain(Lexed("worktrees", &texts.worktrees).shown(|text| {
            let listed: Vec<String> = Worktrees::from(text).listed().iter().map(Said::worktree).collect();
            format!("{listed:?}")
        }))
        .chain(Lexed("prose", &texts.prose).shown(|text| {
            let read = Prose::from(text);
            format!("{} {:?}", read.words(), read.answered())
        }))
        .chain(
            Lexed("report", &texts.reports)
                .shown(|text| format!("{:?}", AgentReport::read(text).as_ref().map(Said::report))),
        )
        .chain(
            Lexed("link", &texts.links)
                .shown(|text| format!("{:?}", JobLink::read(text).map(|linked| linked.job().to_string()))),
        )
        .collect();
    test_failure::golden!("tests/lexed.txt").checked(shown.join("\n"))
}
