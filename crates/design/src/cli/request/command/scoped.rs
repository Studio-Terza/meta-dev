mod boundary;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;

use console_ports::Shown;
use design_messages::{OwnerHistory, Quote, Said};
use file_ports::Files;
use store_ports::Store;
use strum::VariantArray;
use timer_ports::{Elapsed, Timeout};
use transcript_ports::{Instant, Uuid};

use super::Ground;
use super::crew::{Asked, Model, Prompt, Tape};
use super::hook::answers::{Length, Moment, Question};
use super::ideals::Consolidate;
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;
use boundary::{Log, Pull, Scope, Stop};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scoped {
    ideals: PathBuf,
    log: PathBuf,
    cutoff: Instant,
    specs: PathBuf,
    pulls: PathBuf,
    slice: Slice,
    every: usize,
    offset: usize,
}

#[derive(strum::Display, VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "kebab-case")]
enum Slice {
    TuneStop,
    NewStop,
    NewShort,
    NewLow,
}

#[derive(Debug)]
struct Trial {
    index: usize,
    at: Instant,
    scoped: usize,
    candidates: usize,
    ideal: BTreeSet<Uuid>,
    picked: BTreeSet<Uuid>,
    gold: BTreeSet<Uuid>,
    took: Elapsed,
}

#[derive(Debug)]
struct Chosen<'log> {
    index: usize,
    stop: &'log Stop,
}

#[derive(Debug)]
struct Report {
    slice: Slice,
    trials: Vec<Trial>,
}

impl Scoped {
    const TUNED: usize = 7;
    const TENTHS: usize = 10;
    const TIMEOUT: Timeout = Timeout::new(120);
    const MARKDOWN: &'static str = "md";

    pub fn spoken([ideals, log, cutoff, specs, pulls, slice, every, offset]: [&str; 8]) -> Result<Scoped, Failure> {
        Ok(Scoped {
            ideals: PathBuf::from(ideals),
            log: PathBuf::from(log),
            cutoff: Instant::try_new(cutoff.to_owned()).map_err(|_unchecked| Failure::Usage)?,
            specs: PathBuf::from(specs),
            pulls: PathBuf::from(pulls),
            slice: Slice::VARIANTS.iter().find(|known| known.to_string() == slice).copied().ok_or(Failure::Usage)?,
            every: every.parse::<usize>().map_err(|_unparsed| Failure::Usage)?,
            offset: offset.parse::<usize>().map_err(|_unparsed| Failure::Usage)?,
        })
    }

    pub fn answered<F: Files, S: Store>(&self, ground: &Ground<'_, F, S>, tape: &Tape<'_>) -> Result<Uttered, Failure> {
        let files = ground.files();
        let history: Vec<Said> = ground.store().read(OwnerHistory)?;
        let attached = Consolidate::read(files.read_text(&ground.resolved(&self.ideals))?.as_ref());
        let log = Log::read(files.read_text(&ground.resolved(&self.log))?.as_ref());
        let directory = ground.resolved(&self.specs);
        let current: BTreeMap<String, String> = files
            .entries(&directory)?
            .into_iter()
            .filter(|path| path.extension().is_some_and(|extension| extension == Scoped::MARKDOWN))
            .map(|path| {
                let stem = path.file_stem().map_or_default(|stem| stem.to_string_lossy().into_owned());
                Ok((stem, files.read_text(&path)?.as_ref().to_owned()))
            })
            .collect::<Result<_, Failure>>()?;
        let specs = log.specs(&current);
        let pulls = Pull::read(files.read_text(&ground.resolved(&self.pulls))?.as_ref());
        let chosen = self.chosen(log.stops());
        let _unscoped = (&attached, &specs, &pulls);
        let trials = chosen
            .iter()
            .map(|Chosen { index, stop }| {
                let among: Vec<Said> =
                    history.iter().filter(|said| AsRef::<Instant>::as_ref(*said) < stop.at()).cloned().collect();
                let (length, model) = match self.slice {
                    Slice::NewShort => (Length::Short, Model::Haiku),
                    Slice::NewLow => (Length::Sentences, Model::HaikuLow),
                    Slice::TuneStop | Slice::NewStop => (Length::Sentences, Model::Haiku),
                };
                Trial::run(tape, *index, stop, (length, model), &among, &history)
            })
            .collect::<Result<Vec<Trial>, Asked>>()?;
        Ok(Uttered::new(Shown::said(Report { slice: self.slice, trials }), Ok(Outcome::Backtested)))
    }

    fn chosen<'log>(&self, stops: &'log [Stop]) -> Vec<Chosen<'log>> {
        let placed: Vec<&Stop> = match self.slice {
            Slice::TuneStop => {
                let frozen: Vec<&Stop> = stops.iter().filter(|stop| *stop.at() <= self.cutoff).collect();
                let tuned = frozen.len().saturating_mul(Scoped::TUNED) / Scoped::TENTHS;
                frozen.into_iter().take(tuned).collect()
            }
            Slice::NewStop | Slice::NewShort | Slice::NewLow => stops.iter().filter(|stop| *stop.at() > self.cutoff).collect(),
        };
        placed
            .into_iter()
            .enumerate()
            .map(|(index, stop)| Chosen { index, stop })
            .filter(|chosen| chosen.index.checked_rem(self.every).is_none_or(|left| left == self.offset))
            .collect()
    }
}

impl Trial {
    fn run(
        tape: &Tape<'_>,
        index: usize,
        stop: &Stop,
        (length, model): (Length, Model),
        among: &[Said],
        history: &[Said],
    ) -> Result<Trial, Asked> {
        let before = tape.now();
        let question = Question::new(stop.said(), Moment::Stopping).quoting(length);
        let reading = question.reading(among);
        let prompts: Vec<Prompt> = reading.prompts().to_vec();
        let heard = tape.fanned(model, &prompts, Scoped::TIMEOUT)?;
        let took = tape.now().since(before);
        let quoted: Vec<Quote> = reading.quoted(&heard).into_iter().flatten().collect();
        Ok(Trial {
            index,
            at: stop.at().clone(),
            scoped: usize::from(length == Length::Short),
            candidates: among.len(),
            ideal: BTreeSet::new(),
            picked: quoted.iter().map(|quote| AsRef::<Uuid>::as_ref(quote).clone()).collect(),
            gold: stop.gold(history),
            took,
        })
    }

    fn retrieved(&self) -> BTreeSet<&Uuid> {
        self.ideal.iter().chain(&self.picked).collect()
    }

    fn found(&self) -> usize {
        self.gold.iter().filter(|uuid| self.retrieved().contains(uuid)).count()
    }

    fn recall(&self) -> Option<usize> {
        let whole = self.gold.len();
        (whole > 0).then(|| self.found().saturating_mul(Report::PERMILLE) / whole)
    }
}

impl Report {
    const PERMILLE: usize = 1000;
    const HEADER: &'static str =
        "index\tat\tscoped\tcandidates\tideal\tpicked\tretrieved\tgold\tin-ideal\tin-picked\tfound\trecall\tmillis";

    fn median<T: Ord + Copy + Default>(mut values: Vec<T>) -> T {
        values.sort_unstable();
        values.get(values.len() / 2).copied().unwrap_or_default()
    }
}

impl fmt::Display for Trial {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let in_ideal = self.gold.iter().filter(|uuid| self.ideal.contains(*uuid)).count();
        let in_picked = self.gold.iter().filter(|uuid| self.picked.contains(*uuid)).count();
        let recall = self.recall().map_or_else(|| String::from("-"), |permille| permille.to_string());
        write!(
            formatter,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{in_ideal}\t{in_picked}\t{}\t{recall}\t{}",
            self.index,
            self.at,
            self.scoped,
            self.candidates,
            self.ideal.len(),
            self.picked.len(),
            self.retrieved().len(),
            self.gold.len(),
            self.found(),
            self.took
        )
    }
}

impl fmt::Display for Report {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "{}", Report::HEADER)?;
        self.trials.iter().try_for_each(|trial| writeln!(formatter, "{trial}"))?;
        let scored: Vec<usize> = self.trials.iter().filter_map(Trial::recall).collect();
        let mean = scored.iter().sum::<usize>().checked_div(scored.len()).unwrap_or_default();
        let full = scored.iter().filter(|recall| **recall == Report::PERMILLE).count();
        let narrowed = self.trials.iter().filter(|trial| trial.scoped > 0).count();
        let retrieved = Report::median(self.trials.iter().map(|trial| trial.retrieved().len()).collect());
        let took = Report::median(self.trials.iter().map(|trial| trial.took).collect());
        writeln!(
            formatter,
            "summary\tslice\tcases\tscored\tscoped\trecall-permille\tfull\tmedian-retrieved\tmedian-took"
        )?;
        writeln!(
            formatter,
            "summary\t{}\t{}\t{}\t{narrowed}\t{mean}\t{full}\t{retrieved}\t{took}",
            self.slice,
            self.trials.len(),
            scored.len()
        )
    }
}
