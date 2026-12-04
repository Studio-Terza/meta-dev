mod boundary;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;

use console_ports::Shown;
use design_messages::{OwnerHistory, Quote, Said, Unabridged};
use file_ports::Files;
use store_ports::Store;
use strum::VariantArray;
use timer_ports::{Elapsed, Timeout};
use transcript_ports::{Instant, Uuid};

use super::Ground;
use super::crew::{Asked, Model, Prompt, Tape};
use super::hook::answers::{Answers, Format, Length, Moment, Question};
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
    NewJson,
    NewJson150,
    NewJson100,
    NewNum300,
    NewNum750,
    NewNum1500,
    NewNum750Cut,
    NewNum750CutLow,
    NewNum750CutCached,
    NewNum750CutK16,
    NewNum750LinesK16,
    NewNum750Lines2K16,
    NewNum750CutRanked,
    NewLex20,
    NewLex40,
    NewLex80,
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
    injected: usize,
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
                let ranked = match self.slice {
                    Slice::NewLex20 => Some(20),
                    Slice::NewLex40 => Some(40),
                    Slice::NewLex80 => Some(80),
                    Slice::TuneStop
                    | Slice::NewStop
                    | Slice::NewShort
                    | Slice::NewLow
                    | Slice::NewJson
                    | Slice::NewJson150
                    | Slice::NewJson100
                    | Slice::NewNum300
                    | Slice::NewNum750
                    | Slice::NewNum1500
                    | Slice::NewNum750Cut
                    | Slice::NewNum750CutLow
                    | Slice::NewNum750CutCached
                    | Slice::NewNum750CutK16
                    | Slice::NewNum750LinesK16
                    | Slice::NewNum750Lines2K16
                    | Slice::NewNum750CutRanked => None,
                };
                if let Some(kept) = ranked {
                    return Ok(Trial::ranked(*index, stop, kept, &among, &history));
                }
                let chunk = match self.slice {
                    Slice::NewJson150 => 150,
                    Slice::NewJson100 => 100,
                    Slice::NewNum750
                    | Slice::NewNum750Cut
                    | Slice::NewNum750CutLow
                    | Slice::NewNum750CutCached
                    | Slice::NewNum750CutK16
                    | Slice::NewNum750LinesK16
                    | Slice::NewNum750Lines2K16
                    | Slice::NewNum750CutRanked => 750,
                    Slice::NewNum1500 => 1500,
                    _ => 300,
                };
                let (length, model, format) = match self.slice {
                    Slice::NewNum750CutLow => (Length::Sentences, Model::HaikuLow, Format::Numbered),
                    Slice::NewNum750CutCached => (Length::Sentences, Model::Haiku, Format::NumberedCached),
                    Slice::NewNum750LinesK16 => (Length::Sentences, Model::Haiku, Format::NumberedLines),
                    Slice::NewNum750Lines2K16 => (Length::Sentences, Model::Haiku, Format::NumberedTwoLines),
                    Slice::NewNum300
                    | Slice::NewNum750
                    | Slice::NewNum1500
                    | Slice::NewNum750Cut
                    | Slice::NewNum750CutK16
                    | Slice::NewNum750CutRanked => (Length::Sentences, Model::Haiku, Format::Numbered),
                    Slice::NewJson150 | Slice::NewJson100 => (Length::Sentences, Model::Haiku, Format::Json),
                    Slice::NewLex20 | Slice::NewLex40 | Slice::NewLex80 => {
                        (Length::Sentences, Model::Haiku, Format::Headed)
                    }
                    Slice::NewShort => (Length::Short, Model::Haiku, Format::Headed),
                    Slice::NewLow => (Length::Sentences, Model::HaikuLow, Format::Headed),
                    Slice::NewJson => (Length::Sentences, Model::Haiku, Format::Json),
                    Slice::TuneStop | Slice::NewStop => (Length::Sentences, Model::Haiku, Format::Headed),
                };
                let cut = matches!(
                    self.slice,
                    Slice::NewNum750Cut
                        | Slice::NewNum750CutLow
                        | Slice::NewNum750CutCached
                        | Slice::NewNum750CutK16
                        | Slice::NewNum750CutRanked
                )
                .then_some(240);
                let kept = if matches!(
                    self.slice,
                    Slice::NewNum750CutK16
                        | Slice::NewNum750LinesK16
                        | Slice::NewNum750Lines2K16
                        | Slice::NewNum750CutRanked
                ) {
                    16
                } else {
                    8
                };
                let ranked = self.slice == Slice::NewNum750CutRanked;
                Trial::run(tape, *index, stop, (length, model, format, chunk, cut, kept, ranked), &among, &history)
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
            Slice::NewStop
            | Slice::NewShort
            | Slice::NewLow
            | Slice::NewJson
            | Slice::NewJson150
            | Slice::NewJson100
            | Slice::NewNum300
            | Slice::NewNum750
            | Slice::NewNum1500
            | Slice::NewNum750Cut
            | Slice::NewNum750CutLow
            | Slice::NewNum750CutCached
            | Slice::NewNum750CutK16
            | Slice::NewNum750LinesK16
            | Slice::NewNum750Lines2K16
            | Slice::NewNum750CutRanked
            | Slice::NewLex20
            | Slice::NewLex40
            | Slice::NewLex80 => stops.iter().filter(|stop| *stop.at() > self.cutoff).collect(),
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
        (length, model, format, chunk, cut, kept, ranked): (Length, Model, Format, usize, Option<usize>, usize, bool),
        among: &[Said],
        history: &[Said],
    ) -> Result<Trial, Asked> {
        let before = tape.now();
        let question = Question::new(stop.said(), Moment::Stopping)
            .quoting(length)
            .formatted(format)
            .chunked(chunk)
            .cut(cut)
            .keeping(kept)
            .ranking(ranked);
        let reading = question.reading(among);
        let prompts: Vec<Prompt> = reading.prompts().to_vec();
        let heard = tape.fanned(model, &prompts, Scoped::TIMEOUT)?;
        let quoted: Vec<Quote> = reading.quoted(&heard).into_iter().flatten().collect();
        let trimmed = match quoted.first() {
            Some(_first) => tape
                .fanned(Model::Haiku, &[Prompt::from(&question.trimming(&quoted))], Scoped::TIMEOUT)?
                .into_iter()
                .next()
                .flatten(),
            None => None,
        };
        let kept: Vec<Quote> = trimmed
            .and_then(|reply| Answers::kept(&reply, &quoted, question.kept(), question.ranked()))
            .map(|answers| answers.quotes().to_vec())
            .unwrap_or_default();
        let took = tape.now().since(before);
        Ok(Trial {
            index,
            at: stop.at().clone(),
            scoped: quoted.len(),
            candidates: among.len(),
            ideal: BTreeSet::new(),
            picked: kept.iter().map(|quote| AsRef::<Uuid>::as_ref(quote).clone()).collect(),
            gold: stop.gold(history),
            took,
            injected: kept.iter().map(|quote| quote.to_string().chars().count()).sum(),
        })
    }

    fn retrieved(&self) -> BTreeSet<&Uuid> {
        self.ideal.iter().chain(&self.picked).collect()
    }

    fn found(&self) -> usize {
        self.gold.iter().filter(|uuid| self.retrieved().contains(uuid)).count()
    }

    fn words(text: &str) -> Vec<String> {
        text.split(|letter: char| !letter.is_alphanumeric())
            .filter(|word| word.chars().count() >= 3)
            .map(str::to_lowercase)
            .collect()
    }

    fn ranked(index: usize, stop: &Stop, kept: usize, among: &[Said], history: &[Said]) -> Trial {
        let documents: Vec<(Uuid, Vec<String>)> = among
            .iter()
            .map(|said| (AsRef::<Uuid>::as_ref(said).clone(), Trial::words(&Unabridged::from(said).to_string())))
            .collect();
        let count = documents.len().max(1) as f64;
        let average = documents.iter().map(|(_, words)| words.len()).sum::<usize>() as f64 / count;
        let mut holding: BTreeMap<&str, usize> = BTreeMap::new();
        documents.iter().for_each(|(_, words)| {
            words.iter().map(String::as_str).collect::<BTreeSet<&str>>().into_iter().for_each(|word| {
                *holding.entry(word).or_default() += 1;
            });
        });
        let asked: BTreeSet<String> = Trial::words(stop.said().as_ref()).into_iter().collect();
        let mut scored: Vec<(f64, &Uuid)> = documents
            .iter()
            .map(|(uuid, words)| {
                let length = words.len() as f64;
                let score: f64 = asked
                    .iter()
                    .map(|word| {
                        let frequency = words.iter().filter(|seen| *seen == word).count() as f64;
                        let held = holding.get(word.as_str()).copied().unwrap_or_default() as f64;
                        let rarity = ((count - held + 0.5) / (held + 0.5) + 1.0).ln();
                        rarity * frequency * 2.2 / (frequency + 1.2 * (0.25 + 0.75 * length / average.max(1.0)))
                    })
                    .sum();
                (score, uuid)
            })
            .collect();
        scored.sort_by(|left, right| right.0.total_cmp(&left.0));
        Trial {
            index,
            at: stop.at().clone(),
            scoped: 0,
            candidates: among.len(),
            ideal: BTreeSet::new(),
            picked: scored.into_iter().take(kept).map(|(_, uuid)| uuid.clone()).collect(),
            gold: stop.gold(history),
            took: Elapsed::default(),
            injected: 0,
        }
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
        let injected = Report::median(self.trials.iter().map(|trial| trial.injected).collect());
        writeln!(
            formatter,
            "summary\tslice\tcases\tscored\tscoped\trecall-permille\tfull\tmedian-retrieved\tmedian-took\tmedian-injected"
        )?;
        writeln!(
            formatter,
            "summary\t{}\t{}\t{}\t{narrowed}\t{mean}\t{full}\t{retrieved}\t{took}\t{injected}",
            self.slice,
            self.trials.len(),
            scored.len()
        )
    }
}
