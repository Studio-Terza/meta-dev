#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt::Display;

use failure_derive::Embedded;
use file_ports::{Joint, Location, Text};
use grammar::Grammar;
use grammar::bare::Bare;
use grammar::detail::{Cited, Delivery};
use grammar::git::{Blames, Hunks, Range, Worktrees};
use grammar::github::{Remote, Slug};
use grammar::lines::{Fields, KeptLines, Lines};
use grammar::memory::{Citations, Memory};
use grammar::model::Opus;
use grammar::notice::{Exited, Runner, TaskFile, TaskNotice};
use grammar::path::WorkPath;
use grammar::prose::{Length, Prose};
use grammar::report::{BranchName, JobLink};
use grammar::repository::SpecTrailer;
use grammar::served::Served;
use grammar::shell::{Plain, Ran, Reach};
use grammar::span::Span;
use grammar::spec_line::SpecLine;
use grammar::stamp::{Short, Stamp};
use grammar::test_log::TestLine;
use number_ports::{Count, Ordinal};
use test_failure::{Drawn, Embedded, Exit, Failed, Passed, Pattern};

#[derive(Embedded)]
#[embedded("texts.toml", "lexed.txt")]
struct Goldens;

#[test]
fn every_rendered_value_reads_back_as_it_was_rendered() -> Result<Exit, Failed> {
    let [lines, cited, branches, ranges] = [
        "spec: ([a-z0-9-]{1,8}#D[1-9][0-9]{0,5}( \\(part\\))?(, [a-z0-9-]{1,8}#D[1-9][0-9]{0,5}( \\(part\\))?){0,3})?",
        "[a-z0-9-]{1,12}#D[1-9][0-9]{0,8}",
        "[a-z0-9][a-z0-9-]{0,8}(/[a-z0-9][a-z0-9-]{0,8}){1,3}",
        "[1-9][0-9]{0,8},\\+[1-9][0-9]{0,8}",
    ]
    .map(|pattern| Pattern::new(Text::from(pattern)));
    Passed::all([
        Passed::read(&lines, |text| SpecLine::read(text).map(|line| Text::told(&line))),
        Passed::read(&cited, |text| Cited::read(text).map(|read| Text::told(&read))),
        Passed::read(&branches, |text| BranchName::read(text).map(|branch| Text::told(&branch))),
        Passed::read(&ranges, |text| Range::read(text).map(|range| Text::told(&range))),
    ])
}

#[test]
fn a_run_reads_its_verb_from_all_it_spoke_or_else_from_the_first_word_of_it() -> Result<Exit, Failed> {
    let verbed = |line: &str| match Plain::read(&Text::from(line), Reach::Plain) {
        Ok(plain) => plain.ran().first().and_then(Ran::verbed::<Ordinal>),
        Err(_unreadable) => None,
    };
    Passed::all([
        Passed::equal(&verbed("git 1"), &Some(Ordinal::default())),
        Passed::equal(&verbed("git 2 now"), &Some(Ordinal::default().next())),
        Passed::equal(&verbed("git now 7"), &None),
        Passed::equal(&verbed("git"), &None),
    ])
}

#[test]
fn prose_is_short_until_it_has_as_many_words_as_the_long_kind() -> Result<Exit, Failed> {
    let prose = Prose::from(&Text::from("Shall I  merge?"));
    let lengths = [2, 3, 4].map(|long| prose.length(Count::new(long)));
    Passed::equal(&lengths, &[Length::Long, Length::Long, Length::Short])
}

#[test]
fn a_cited_project_is_lowercase_letters_digits_and_hyphens() -> Result<Exit, Failed> {
    let names = Drawn::of("[a-z0-9-]{1,12}");
    let misnames = Drawn::of("[a-z0-9-]{0,4}[A-Z #_.][a-z0-9-]{0,4}|");
    Passed::always(&Drawn::of((names, misnames, Drawn::<Ordinal>::any())), |(named, misnamed, detail)| {
        let cited = |project: String| Cited::new(&Text::new(project), detail, Delivery::Complete).is_some();
        Passed::equal(&[cited(named), cited(misnamed)], &[true, false])
    })
}

#[test]
fn a_spec_line_renders_the_details_it_was_built_from() -> Result<Exit, Failed> {
    Passed::always(&Drawn::of((Drawn::of("[a-z0-9-]{1,12}"), Drawn::<Ordinal>::any())), |(project, detail)| {
        let cited = Cited::new(&Text::told(&project), detail, Delivery::Partial);
        let line = SpecLine::new(cited.into_iter().collect());
        Passed::equal(&line.to_string(), &format!("spec: {project}#D{detail} (part)"))
    })
}

#[derive(Debug, serde::Deserialize)]
struct Texts {
    bare: Vec<Text>,
    models: Vec<Text>,
    cited: Vec<Text>,
    spans: Vec<Text>,
    spec_lines: Vec<Text>,
    lines: Vec<Text>,
    notices: Vec<Text>,
    exits: Vec<Text>,
    stems: Vec<Text>,
    served: Vec<Text>,
    shell: Vec<Text>,
    logs: Vec<Text>,
    trailers: Vec<Text>,
    slugs: Vec<Text>,
    remotes: Vec<Text>,
    memories: Vec<Text>,
    citations: Vec<Text>,
    stamps: Vec<Text>,
    shorts: Vec<Text>,
    diffs: Vec<Text>,
    blames: Vec<Text>,
    worktrees: Vec<Text>,
    prose: Vec<Text>,
    links: Vec<Text>,
    paths: Vec<Text>,
}

#[derive(derive_more::Display, Debug)]
#[display("{spoken:?} {pushed:?} {branched:?} {edits:?} {named:?} {ended} {unruled} {interpreted} {merges}")]
struct Said {
    spoken: Vec<Text>,
    pushed: Vec<Text>,
    branched: Vec<Text>,
    edits: Vec<Text>,
    named: Vec<Text>,
    ended: Text,
    unruled: Count,
    interpreted: Count,
    merges: Count,
}

#[derive(derive_more::Display, Debug)]
#[display("{_0:?}")]
struct Shown<Held>(Held);

#[derive(derive_more::Display, Debug)]
#[display("{_0} {_1:?}")]
struct Beside<First, Second>(First, Second);

impl From<&Plain> for Said {
    fn from(plain: &Plain) -> Said {
        let (spoken, branched) = (plain.ran(), plain.branched());
        Said {
            spoken: spoken.iter().map(|ran| Text::told(&Beside(&ran.program, ran.said(Text::clone)))).collect(),
            pushed: plain.pushes().iter().map(|pushed| pushed.made(|at| Text::told(&Shown(at)))).collect(),
            branched: branched.iter().map(|made| Text::told(&Beside(&made.branch, &made.directory))).collect(),
            edits: plain
                .edits()
                .iter()
                .map(|edited| edited.made(|edit, at| Text::told(&Beside(Shown(edit), at))))
                .collect(),
            named: plain.named().iter().map(Text::told).collect(),
            ended: plain.ending(|ended| Text::told(&Shown(ended))),
            unruled: Count::of(plain.unruled()),
            interpreted: Count::of(plain.interpreted()),
            merges: Count::of(plain.merges()),
        }
    }
}

#[derive(Debug)]
struct Lexed<'texts, Named>(Named, &'texts [Text]);

#[derive(derive_more::Display, Debug)]
#[display("{named} {text:?}: {read}")]
struct Line<'texts, Named, Spelled> {
    named: Named,
    text: &'texts Text,
    read: Spelled,
}

impl<Named: Display> Lexed<'_, Named> {
    fn shown<Spelled: Display>(&self, read: impl Fn(&Text) -> Spelled) -> impl Iterator<Item = Text> {
        self.1.iter().map(move |text| Text::told(&Line { named: &self.0, text, read: read(text) }))
    }
}

#[test]
fn every_grammar_reads_its_fixture_texts_as_the_golden_says() -> Result<Exit, Failed> {
    let texts: Texts = Goldens::tree().cases(&Location::from("texts.toml"))?;
    let shown: Vec<Text> = Lexed("bare", &texts.bare)
        .shown(|text| format!("{:?}", Bare::read(text).map(|_bare| text)))
        .chain(Lexed("model", &texts.models).shown(|text| format!("{:?}", Opus::read(text))))
        .chain(Lexed("cited", &texts.cited).shown(|text| {
            let each: Vec<String> = Cited::each(text).iter().map(ToString::to_string).collect();
            format!("{each:?}")
        }))
        .chain(Lexed("span", &texts.spans).shown(|text| format!("{:?}", Span::read(text).map(Span::timeout))))
        .chain(Lexed("spec line", &texts.spec_lines).shown(|text| {
            let cited =
                SpecLine::read(text).map(|line| line.cited().iter().map(ToString::to_string).collect::<Vec<_>>());
            format!("{cited:?}")
        }))
        .chain(Lexed("lines", &texts.lines).shown(|text| {
            let lines: Vec<Text> = Lines::from(text).into_iter().collect();
            let kept: Vec<Text> = KeptLines::from(text).into_iter().collect();
            let fields: Vec<Vec<Text>> = lines.iter().map(|line| Fields::from(line).as_ref().to_vec()).collect();
            format!("{lines:?} {kept:?} {fields:?}")
        }))
        .chain(
            Lexed("notice", &texts.notices)
                .shown(|text| format!("{:?}", TaskNotice::read(text).map(|notice| notice.made(Text::clone)))),
        )
        .chain(Lexed("stem", &texts.stems).shown(|text| {
            let file = TaskFile::read(text);
            format!("{:?} {:?}", file.as_ref().map(TaskFile::ids), Runner::read(text))
        }))
        .chain(Lexed("exit", &texts.exits).shown(|text| format!("{:?}", Exited::read(text))))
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
        .chain(Lexed("diff", &texts.diffs).shown(|text| {
            let hunks = Hunks::read(text);
            let read: Vec<String> = hunks
                .iter()
                .flat_map(Hunks::listed)
                .map(|hunk| hunk.made(|path, range| format!("{path} -L {range}")))
                .collect();
            format!("{read:?}")
        }))
        .chain(Lexed("blame", &texts.blames).shown(|text| {
            let blames = Blames::read(text);
            format!("{:?}", blames.iter().flat_map(Blames::listed).collect::<Vec<&Text>>())
        }))
        .chain(
            Lexed("verb", &texts.served)
                .shown(|text| format!("{:?}", Served::read(text).map(|served| served.made(Text::clone)))),
        )
        .chain(Lexed("plain parts", &texts.shell).shown(|text| {
            let read = Plain::read(text, Reach::Plain);
            format!("{:?}", read.as_ref().map(|plain| Text::told(&Said::from(plain))).map_err(ToString::to_string))
        }))
        .chain(Lexed("worktrees", &texts.worktrees).shown(|text| {
            let worktrees = Worktrees::read(text);
            let each = worktrees.iter().flat_map(Worktrees::listed);
            let listed: Vec<Text> = each
                .map(|held| {
                    held.made(|path, head, branch| {
                        Text::told(&Beside(Beside(path, head), branch.map(|named| Text::told(&named))))
                    })
                })
                .collect();
            format!("{listed:?}")
        }))
        .chain(Lexed("prose", &texts.prose).shown(|text| {
            let read = Prose::from(text);
            let brief = [1, 5, 20].map(|long| read.length(Count::new(long)) == Length::Short);
            format!("{brief:?} {:?}", read.made(Text::clone))
        }))
        .chain(
            Lexed("link", &texts.links)
                .shown(|text| format!("{:?}", JobLink::read(text).map(|linked| linked.made(|job| job.to_string())))),
        )
        .chain(
            Lexed("path", &texts.paths)
                .shown(|text| format!("{:?}", WorkPath::read(text).map(|read| read.made(Location::clone)))),
        )
        .collect();
    Goldens::tree().golden(&Location::from("lexed.txt")).checked(Joint::Rows.joining(shown))
}
