use std::collections::BTreeMap;
use std::process::ExitCode;
use std::time::Duration;

use file_ports::{Disk, FileFailure, Files, Location, Text};
use invariants::{Ignore, Ignoring};
use json_ports::Json;
use pipeline::{Frontier, Walk, Walked};
use syntax::{Failure, File, Judged, Metadata};
use test_failure::{Drawn, Failed, Passed, Trials};
use timer_ports::{Elapsed, Wall};

#[derive(strum::Display, Clone, Copy, Debug)]
enum Ignored {
    #[strum(serialize = "an unset or unreadable FUZZ_SECONDS is the default budget")]
    Unset,
}

impl Ignore for Ignored {}

const WORKSPACE: &str = r#"{"workspace_root":"/w","packages":[{"name":"w","manifest_path":"/w/Cargo.toml","targets":[],"dependencies":[],"features":{},"metadata":null}]}"#;
const PLACES: [&str; 2] = ["/w/src/lib.rs", "/w/tests/t.rs"];
const BYTES: usize = 512;
const SWAPS: usize = 6;
const SECONDS: Option<&str> = option_env!("FUZZ_SECONDS");
const DEFAULT_SECONDS: u64 = 5;

struct Corpus;

#[derive(Debug)]
struct Batches {
    deadline: Wall,
    sources: Drawn<Text>,
    ran: Option<Result<ExitCode, Failed>>,
}

#[test]
fn no_source_panics_the_lints_or_is_judged_two_ways() -> Result<ExitCode, Failed> {
    let seconds = SECONDS.and_then(|text| text.parse().ignoring(Ignored::Unset));
    let deadline = Wall::now().after(Elapsed::from(Duration::from_secs(seconds.unwrap_or(DEFAULT_SECONDS))));
    Walk::walked(Batches { deadline, sources: Corpus::sources()?, ran: None })
}

impl Frontier for Batches {
    type Reached = Result<ExitCode, Failed>;

    fn stepped(self) -> Walked<Batches, Result<ExitCode, Failed>> {
        let Batches { deadline, sources, ran } = self;
        match ran {
            Some(Err(failed)) => Walked::Reached(Err(failed)),
            _ if Wall::now() >= deadline => Walked::Reached(Passed::all(ran)),
            Some(Ok(_)) | None => {
                let batch = sources.tried(Trials::Fresh, |source| Corpus::judged(&source));
                Walked::Going(Batches { deadline, sources, ran: Some(batch) })
            }
        }
    }
}

impl Corpus {
    const FOLDER: &'static str = "tests/.corpus";

    fn sources() -> Result<Drawn<Text>, Failed> {
        let held = Disk.entries(&Location::from(Corpus::FOLDER))?;
        let read = held.iter().map(|file| Disk.read_text(file)).collect::<Result<Vec<Text>, FileFailure>>()?;
        let known = Drawn::chosen(read);
        let swaps = Drawn::<usize>::any().many(0..SWAPS);
        let bytes = Drawn::<u8>::any().many(0..BYTES);
        Ok(Drawn::either(vec![
            bytes.mapped(|raw| Text::new(raw.into_iter().map(char::from).collect::<String>())),
            Drawn::of((known, swaps)).mapped(|(text, drawn)| Corpus::swapped(&text, &drawn)),
        ]))
    }

    fn swapped(text: &Text, swaps: &[usize]) -> Text {
        let letters: Vec<char> = text.to_string().chars().collect();
        let words = letters.chunk_by(|left, right| left.is_alphanumeric() == right.is_alphanumeric());
        let pieces: Vec<String> = words.map(String::from_iter).collect();
        let pairs = swaps.as_chunks().0.iter();
        let from: BTreeMap<usize, usize> = pairs.map(|[at, other]| (at % pieces.len(), other % pieces.len())).collect();
        let read = (0..pieces.len()).filter_map(|at| pieces.get(*from.get(&at).unwrap_or(&at)));
        Text::new(read.map(String::as_str).collect::<String>())
    }

    fn judged(source: &Text) -> Result<ExitCode, Failed> {
        let metadata = Text::new(WORKSPACE.to_owned()).decoded::<Json, Metadata>()?;
        let judged = || {
            let read = PLACES.iter().map(|path| metadata.file(&Location::from(*path), source));
            match read.collect::<Result<Vec<File<'_>>, Failure>>() {
                Ok(files) => Judged::of(&metadata, &files, None).to_string(),
                Err(refused) => refused.to_string(),
            }
        };
        Passed::equal(&judged(), &judged())
    }
}
