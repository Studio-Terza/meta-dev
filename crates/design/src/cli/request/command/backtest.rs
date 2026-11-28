mod boundary;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Range;
use std::path::PathBuf;

use console_ports::Shown;
use design_messages::{OwnerHistory, Quote, Said};
use file_ports::Files;
use pipeline::Measure;
use store_ports::Store;
use strum::VariantArray;
use timer_ports::{Elapsed, Timeout};
use transcript_ports::{Body, Instant, Uuid};

use super::Ground;
use super::crew::{Asked, Model, Prompt, Tape};
use super::hook::answers::{Moment, Question, Reading};
use super::levels::{Level, Placing, Tree};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;
use boundary::{Log, Logged, Pair};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backtest {
    levels: PathBuf,
    log: PathBuf,
    cutoff: Instant,
    pairs: PathBuf,
    slice: Slice,
    every: usize,
    offset: usize,
}

#[derive(strum::Display, VariantArray, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[strum(serialize_all = "kebab-case")]
enum Slice {
    TuneStop,
    TunePair,
    NewStop,
    TestStop,
    TestPair,
}

#[derive(Debug)]
struct Case {
    slice: Slice,
    index: usize,
    said: Body,
    gold: BTreeSet<Uuid>,
}

#[derive(Debug)]
struct Placed<Item> {
    slice: Slice,
    index: usize,
    item: Item,
}

#[derive(Debug)]
struct Trial<'case> {
    case: &'case Case,
    placed: Option<Level>,
    retrieved: BTreeSet<Uuid>,
    took: Elapsed,
    spread: Spread,
}

#[derive(Clone, Copy, Debug, Measure)]
struct Share {
    gold: usize,
    found: usize,
}

#[derive(Clone, Debug, Measure)]
struct Spread(BTreeMap<Level, Share>);

#[derive(Debug)]
struct Searched<'history> {
    placed: Option<Level>,
    reading: Reading<'history>,
}

#[derive(Debug)]
struct Report<'case> {
    slice: Slice,
    trials: Vec<Trial<'case>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Permille(usize);

impl Backtest {
    const TUNED: usize = 7;
    const TENTHS: usize = 10;
    const WAVE: usize = 1;
    const TIMEOUT: Timeout = Timeout::new(120);

    pub fn spoken([levels, log, cutoff, pairs, slice, every, offset]: [&str; 7]) -> Result<Backtest, Failure> {
        Ok(Backtest {
            levels: PathBuf::from(levels),
            log: PathBuf::from(log),
            cutoff: Instant::try_new(cutoff.to_owned()).map_err(|_unchecked| Failure::Usage)?,
            pairs: PathBuf::from(pairs),
            slice: Slice::VARIANTS.iter().find(|known| known.to_string() == slice).copied().ok_or(Failure::Usage)?,
            every: every.parse::<usize>().map_err(|_unparsed| Failure::Usage)?,
            offset: offset.parse::<usize>().map_err(|_unparsed| Failure::Usage)?,
        })
    }

    pub fn answered<F: Files, S: Store>(&self, ground: &Ground<'_, F, S>, tape: &Tape<'_>) -> Result<Uttered, Failure> {
        let files = ground.files();
        let tree = Tree::planted(&Tree::read(files.read_text(&ground.resolved(&self.levels))?.as_ref()));
        let history: Vec<Said> =
            ground.store().read(OwnerHistory)?.into_iter().filter(|said| tree.held(said.as_ref()).is_some()).collect();
        let cases = match self.slice {
            Slice::TuneStop | Slice::NewStop | Slice::TestStop => {
                self.stopped(&history, &Log::read(files.read_text(&ground.resolved(&self.log))?.as_ref()))
            }
            Slice::TunePair | Slice::TestPair => {
                self.paired(&tree, &Pair::read(files.read_text(&ground.resolved(&self.pairs))?.as_ref()))
            }
        };
        let chosen: Vec<&Case> = cases.iter().collect();
        let levels: BTreeMap<Level, Vec<Said>> = Measure::total(
            history.iter().map(|said| BTreeMap::from([(tree.level(said.as_ref()), vec![said.clone()])])),
        );
        let trials = chosen
            .chunks(Backtest::WAVE)
            .map(|wave| Trial::waved(tape, &tree, &levels, &history, wave))
            .collect::<Result<Vec<Vec<Trial<'_>>>, Asked>>()?;
        let report = Report { slice: self.slice, trials: trials.into_iter().flatten().collect() };
        Ok(Uttered::new(Shown::said(report), Ok(Outcome::Backtested)))
    }

    fn wanted<Item>(&self, placed: Placed<Item>) -> Option<Placed<Item>> {
        let strided = placed.index.checked_rem(self.every).is_none_or(|left| left == self.offset);
        (placed.slice == self.slice && strided).then_some(placed)
    }

    fn stopped(&self, history: &[Said], log: &Log) -> Vec<Case> {
        let frozen: Vec<&Logged> = log.stops().iter().filter(|stop| *stop.at() <= self.cutoff).collect();
        let fresh = log.stops().iter().filter(|stop| *stop.at() > self.cutoff);
        let old = frozen.iter().enumerate().map(|(index, stop)| Placed {
            slice: Backtest::split(index, frozen.len(), [Slice::TuneStop, Slice::TestStop]),
            index,
            item: *stop,
        });
        let new = fresh.enumerate().map(|(index, stop)| Placed { slice: Slice::NewStop, index, item: stop });
        old.chain(new)
            .filter_map(|placed| self.wanted(placed))
            .map(|placed| Case {
                slice: placed.slice,
                index: placed.index,
                said: placed.item.said().clone(),
                gold: history.iter().filter_map(|said| placed.item.quoted(said.as_ref())).cloned().collect(),
            })
            .collect()
    }

    fn paired(&self, tree: &Tree, pairs: &[Pair]) -> Vec<Case> {
        let kept: Vec<&Pair> = pairs.iter().filter(|pair| tree.held(pair.answer()).is_some()).collect();
        kept.iter()
            .enumerate()
            .map(|(index, pair)| Placed {
                slice: Backtest::split(index, kept.len(), [Slice::TunePair, Slice::TestPair]),
                index,
                item: *pair,
            })
            .filter_map(|placed| self.wanted(placed))
            .map(|placed| Case {
                slice: placed.slice,
                index: placed.index,
                said: placed.item.question().clone(),
                gold: BTreeSet::from([placed.item.answer().clone()]),
            })
            .collect()
    }

    fn split(index: usize, count: usize, [tune, test]: [Slice; 2]) -> Slice {
        if index < count.saturating_mul(Backtest::TUNED) / Backtest::TENTHS { tune } else { test }
    }
}

impl<'case> Trial<'case> {
    fn waved(
        tape: &Tape<'_>,
        tree: &Tree,
        levels: &BTreeMap<Level, Vec<Said>>,
        history: &[Said],
        wave: &[&'case Case],
    ) -> Result<Vec<Trial<'case>>, Asked> {
        let before = tape.now();
        let placings: Vec<Prompt> = wave.iter().map(|case| Prompt::from(&Placing::new(&case.said))).collect();
        let placed = tape.fanned(Model::Haiku, &placings, Backtest::TIMEOUT)?;
        let questions: Vec<Question> = wave.iter().map(|case| Question::new(&case.said, Moment::Stopping)).collect();
        let searched: Vec<Searched<'_>> = questions
            .iter()
            .zip(&placed)
            .map(|(question, reply)| {
                let level = reply.as_ref().and_then(Level::placed);
                let among = level.map_or(history, |found| levels.get(&found).map_or_default(Vec::as_slice));
                Searched { placed: level, reading: question.reading(among) }
            })
            .collect();
        let prompts: Vec<Prompt> =
            searched.iter().flat_map(|search| search.reading.prompts().iter().cloned()).collect();
        let heard = tape.fanned(Model::Haiku, &prompts, Backtest::TIMEOUT)?;
        let took = tape.now().since(before);
        let spans: Vec<Range<usize>> = searched
            .iter()
            .scan(0_usize, |at, search| {
                let start = *at;
                *at = start.saturating_add(search.reading.prompts().len());
                Some(start..*at)
            })
            .collect();
        Ok(wave
            .iter()
            .zip(searched)
            .zip(spans)
            .map(|((case, search), span)| {
                let quoted: Vec<Quote> =
                    search.reading.quoted(heard.get(span).unwrap_or_default()).into_iter().flatten().collect();
                let picked: BTreeSet<&Uuid> = quoted.iter().map(AsRef::as_ref).collect();
                let retrieved: BTreeSet<Uuid> =
                    picked.iter().flat_map(|uuid| [*uuid].into_iter().chain(tree.ancestors(uuid))).cloned().collect();
                let spread = Spread(Measure::total(case.gold.iter().map(|uuid| {
                    let found = retrieved.get(uuid).map_or_default(|_found| 1);
                    BTreeMap::from([(tree.level(uuid), Share { gold: 1, found })])
                })));
                Trial { case, placed: search.placed, retrieved, took, spread }
            })
            .collect())
    }

    fn found(&self) -> usize {
        self.case.gold.intersection(&self.retrieved).count()
    }

    fn recall(&self) -> Permille {
        Permille::of(self.found(), self.case.gold.len())
    }
}

impl Report<'_> {
    const PERCENTILE: usize = 90;
    const WHOLE: usize = 100;
    const HEADER: &'static str =
        "slice\tindex\tplaced\tgold\tretrieved\tfound\trecall\tmillis\tideal\thigh-level\tfeature\timpl";

    fn ranked<T: Ord + Copy + Default>(mut values: Vec<T>, part: usize, whole: usize) -> T {
        values.sort_unstable();
        let at = values.len().saturating_mul(part).checked_div(whole).unwrap_or_default();
        values.get(at).copied().unwrap_or_default()
    }
}

impl Permille {
    const WHOLE: usize = 1000;

    fn of(part: usize, whole: usize) -> Permille {
        Permille(part.saturating_mul(Permille::WHOLE).checked_div(whole).unwrap_or(Permille::WHOLE))
    }

    fn mean(values: &[Permille]) -> Permille {
        Permille(values.iter().map(|value| value.0).sum::<usize>().checked_div(values.len()).unwrap_or_default())
    }
}

impl fmt::Display for Permille {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{:03}", self.0 / Permille::WHOLE, self.0 % Permille::WHOLE)
    }
}

impl fmt::Display for Trial<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let placed = self.placed.map_or_else(|| String::from("unplaced"), |level| level.to_string());
        write!(
            formatter,
            "{}\t{}\t{placed}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.case.slice,
            self.case.index,
            self.case.gold.len(),
            self.retrieved.len(),
            self.found(),
            self.recall(),
            self.took,
            self.spread
        )
    }
}

impl fmt::Display for Spread {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shares: Vec<String> = Level::VARIANTS
            .iter()
            .map(|level| self.0.get(level).copied().unwrap_or_default())
            .map(|share| format!("{}/{}", share.found, share.gold))
            .collect();
        formatter.write_str(&shares.join("\t"))
    }
}

impl fmt::Display for Report<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "{}", Report::HEADER)?;
        self.trials.iter().try_for_each(|trial| writeln!(formatter, "{trial}"))?;
        let recalls: Vec<Permille> = self.trials.iter().map(Trial::recall).collect();
        let full = recalls.iter().filter(|recall| recall.0 == Permille::WHOLE).count();
        let retrieved = Report::ranked(self.trials.iter().map(|trial| trial.retrieved.len()).collect(), 1, 2);
        let took: Vec<Elapsed> = self.trials.iter().map(|trial| trial.took).collect();
        let spread = Spread::total(self.trials.iter().map(|trial| trial.spread.clone()));
        writeln!(
            formatter,
            "summary\tslice\tcases\trecall\tfull\tretrieved\tmillis\tp90\tideal\thigh-level\tfeature\timpl"
        )?;
        writeln!(
            formatter,
            "summary\t{}\t{}\t{}\t{}\t{retrieved}\t{}\t{}\t{spread}",
            self.slice,
            self.trials.len(),
            Permille::mean(&recalls),
            Permille::of(full, self.trials.len()),
            Report::ranked(took.clone(), 1, 2),
            Report::ranked(took, Report::PERCENTILE, Report::WHOLE)
        )
    }
}
