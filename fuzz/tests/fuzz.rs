use std::collections::BTreeMap;
use std::sync::Arc;

use console_ports::Argument;
use file_ports::{Bytes, Joint, Location, Text};
use invariants::Holding;
use lint::{Lint, Root};
use newtype_derive::Arbitrary;
use number_ports::Count;
use pipeline::{Frontier, Walk, Walked};
use test_failure::{Drawn, Failed, Nesting, Passed, Runs, Trials};
use timer_ports::{Deadline, Due, Timeout, Wall};
use toml_derive::Configured;
use toml_ports::Configured;
use workspace::Holding as Tree;

#[derive(thiserror::Error, Debug)]
enum Invariant {
    #[error("every rule a shape names has a production in the grammar")]
    Grown,
}

#[derive(Configured, Debug, serde::Deserialize)]
#[configured("grammar.toml")]
struct Grammar {
    budget: Timeout,
    batch: Runs,
    place: Location,
    root: Text,
    manifest: Location,
    package: Text,
    files: Vec<Location>,
    noise: Count,
    chunk: Count,
    nesting: Nesting,
    deep: Deep,
    rules: BTreeMap<Rule, Production>,
}

#[derive(Debug, serde::Deserialize)]
struct Deep {
    opening: Text,
    closing: Text,
    shells: Vec<Shell>,
}

#[derive(Clone, Debug, serde::Deserialize)]
struct Shell {
    open: Text,
    close: Text,
    most: Count,
}

#[derive(Debug, serde::Deserialize)]
struct Production {
    #[serde(default)]
    most: Option<Count>,
    flat: Vec<Vec<Part>>,
    #[serde(default)]
    grown: Vec<Vec<Part>>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
enum Part {
    Named(Rule),
    Said(Text),
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "UPPERCASE")]
enum Rule {
    Letters,
    Name,
    Type,
    Types,
    Expression,
    Arguments,
    Statements,
    Attribute,
    Visibility,
    Function,
    Functions,
    Item,
    Items,
    File,
}

#[derive(Clone, Debug)]
struct Input {
    file: Location,
    manifest: Bytes,
    source: Bytes,
}

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
enum Damage {
    Kept,
    Cut,
    Replaced,
    Inserted,
}

#[derive(Debug)]
struct Batches {
    grammar: Arc<Grammar>,
    deadline: Deadline,
    inputs: Drawn<Input>,
    ran: Option<Result<Passed, Failed>>,
}

impl Frontier for Batches {
    type Reached = Result<Passed, Failed>;

    fn stepped(self) -> Walked<Batches, Result<Passed, Failed>> {
        let Batches { grammar, deadline, inputs, ran } = self;
        match (ran, deadline.due(Wall::now())) {
            (Some(Err(failed)), _) => Walked::Reached(Err(failed)),
            (last @ (Some(Ok(_)) | None), Due::Passed) => Walked::Reached(Passed::all(last)),
            (Some(Ok(_)) | None, Due::Pending) => {
                let batch = inputs.tried(Trials::Fresh(grammar.batch), |input| grammar.checked(input));
                Walked::Going(Batches { grammar, deadline, inputs, ran: Some(batch) })
            }
        }
    }
}

impl Grammar {
    fn inputs(self: &Arc<Grammar>) -> Drawn<Input> {
        let package = Bytes::from(&self.package);
        let files = Drawn::chosen(self.files.clone());
        let noise = || Drawn::any().many(self.noise);
        let sourced = |manifest: Bytes, sources: Drawn<Bytes>| {
            Drawn::of((files.clone(), sources)).mapped(move |(file, source)| Input {
                file,
                manifest: manifest.clone(),
                source,
            })
        };
        let manifests = Drawn::of((files.clone(), noise())).mapped(|(file, manifest)| Input {
            file,
            manifest: Bytes::new(manifest),
            source: Bytes::default(),
        });
        let sizes = Drawn::chosen(self.chunk.each().collect());
        let whole = self.drawn(Rule::File, &BTreeMap::new());
        let damaged =
            Drawn::of((whole, sizes, noise(), Drawn::<Damage>::any())).mapped(|(text, size, between, damage)| {
                let chunks = size.chunked(Bytes::from(&text).as_ref());
                Bytes::new(damage.dealt(&chunks, between))
            });
        Drawn::either(vec![
            manifests,
            sourced(package.clone(), noise().mapped(Bytes::new)),
            sourced(package.clone(), damaged),
            sourced(package, self.nested()),
        ])
    }

    fn nested(self: &Arc<Grammar>) -> Drawn<Bytes> {
        let core = self.drawn(Rule::Expression, &BTreeMap::new());
        let shells = self.deep.shells.iter().map(|shell| {
            let (grammar, Shell { open, close, most }) = (Arc::clone(self), shell.clone());
            let depths = Drawn::chosen(most.each().collect());
            Drawn::of((core.clone(), depths)).mapped(move |(inside, depth)| {
                let repeated = |side: &Text| Joint::Run.joining(depth.each().map(|_time| side));
                let Deep { opening, closing, .. } = &grammar.deep;
                Bytes::from(&Joint::Run.joining([opening, &repeated(&open), &inside, &repeated(&close), closing]))
            })
        });
        Drawn::either(shells.collect())
    }

    fn drawn(self: &Arc<Grammar>, rule: Rule, bound: &BTreeMap<Rule, Drawn<Text>>) -> Drawn<Text> {
        match (bound.get(&rule), self.rules.get(&rule).holding(Invariant::Grown)) {
            (Some(inner), _production) => inner.clone(),
            (None, Production { most, flat, grown }) => {
                let flats = self.shaped(flat, bound);
                let (grammar, around) = (Arc::clone(self), bound.clone());
                let nested = match grown.as_slice() {
                    [] => flats,
                    [..] => flats.nested(self.nesting, move |inner| {
                        let within = around.clone().into_iter().chain([(rule, inner)]).collect();
                        let production = grammar.rules.get(&rule).holding(Invariant::Grown);
                        grammar.shaped(&production.grown, &within)
                    }),
                };
                match *most {
                    Some(repeats) => nested.many(repeats).mapped(|each| Joint::Run.joining(each)),
                    None => nested,
                }
            }
        }
    }

    fn shaped(self: &Arc<Grammar>, shapes: &[Vec<Part>], bound: &BTreeMap<Rule, Drawn<Text>>) -> Drawn<Text> {
        let choices = shapes.iter().map(|shape| {
            let parts = shape.iter().map(|part| match part {
                Part::Named(rule) => self.drawn(*rule, bound),
                Part::Said(text) => Drawn::chosen(vec![text.clone()]),
            });
            Drawn::of(parts.collect::<Vec<Drawn<Text>>>()).mapped(|said| Joint::Run.joining(said))
        });
        Drawn::either(choices.collect())
    }

    fn checked(&self, input: Input) -> Result<Passed, Failed> {
        let Input { file, manifest, source } = input;
        let held = [(self.place.join(&self.manifest), manifest), (self.place.join(file), source)];
        let files = Tree::from(BTreeMap::from(held));
        let root = Root::new(self.place.clone());
        let lint = Lint::from_args(&[Argument::from(&self.root)]);
        let [once, again] = [lint.told(&files, &root)?, lint.told(&files, &root)?];
        Passed::equal(&once, &again)
    }
}

impl Damage {
    fn dealt<Held: Clone>(self, chunks: &[Vec<Held>], noise: Vec<Held>) -> Vec<Held> {
        match (self, chunks) {
            (Damage::Cut, [first, ..]) => first.clone(),
            (Damage::Replaced, [first, _, rest @ ..]) | (Damage::Inserted, [first, rest @ ..]) => {
                [first.clone(), noise, rest.concat()].concat()
            }
            (Damage::Kept, _) | (Damage::Replaced, [_]) | (_, []) => chunks.concat(),
        }
    }
}

#[test]
fn no_input_panics_the_runner_or_breaks_its_promises() -> Result<Passed, Failed> {
    let grammar = Arc::new(Grammar::configured()?);
    let deadline = Deadline::after(Wall::now(), grammar.budget);
    let inputs = grammar.inputs();
    Walk::walked(Batches { grammar, deadline, inputs, ran: None })
}
