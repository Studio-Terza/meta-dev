mod boundary;

use std::collections::BTreeSet;

use claude_ports::{Prompt, Reply, Unreplied};
use console_ports::Shown;
use design_messages::Said;
use dispatch_ports::Unanswered;
use invariants::Ignoring;
use machine::{Boxed, Edge, Ended, Next, steps};
use newtype::Wrapping;
use toml_ports::Toml;
use transcript_ports::{Instant, Uuid};

use super::super::hook::answers::{Answers, Moment, Search, Unread};
use super::super::hook::tree::{Building, Grove, Growing, Planted, Sought, Tree};
use super::slice::Stop;
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use boundary::{Comparison, Showing, Stopped};

#[derive(Next, Debug)]
pub enum Comparing {
    Planting(Boxed<Building<Rooting>>),
    Single(Boxed<Search<Paired>>),
    Growing(Boxed<Growing<Grafting>>),
    Seeking(Boxed<Sought<Paired>>),
    Judging(Boxed<Judging>),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Debug)]
pub struct Run {
    rest: Vec<Stop>,
    history: Vec<Said>,
    tree: Tree,
    through: Instant,
    scratch: Place,
    stops: Vec<Stopped>,
}

#[derive(Debug)]
enum Arm {
    Single,
    Tree { single: Showing, grafted: Unread },
}

#[derive(Edge, Debug)]
#[edge(on = Planted, to = Comparing, by = Rooting::rooted)]
pub struct Rooting {
    run: Run,
}

#[derive(Edge, Debug)]
#[edge(on = Planted, to = Comparing, by = Grafting::grafted)]
pub struct Grafting {
    stop: Stop,
    single: Showing,
    run: Run,
}

#[derive(Edge, Debug)]
#[edge(on = Answers, to = Comparing, by = Paired::answered)]
pub struct Paired {
    stop: Stop,
    arm: Arm,
    run: Run,
}

impl Run {
    pub fn begun(rest: Vec<Stop>, history: Vec<Said>, cutoff: Instant, scratch: Place) -> Comparing {
        let rooted: Vec<Said> =
            history.iter().filter(|said| AsRef::<Instant>::as_ref(*said) < &cutoff).cloned().collect();
        let place = scratch.clone();
        let run = Run { rest, history, tree: Tree::default(), through: cutoff, scratch, stops: Vec::new() };
        Comparing::Planting(Boxed::new(Grove::planted(&rooted, &place, Rooting { run })))
    }

    fn next(mut self) -> Comparing {
        if let Some(stop) = self.rest.pop() {
            let among = stop.before(&self.history);
            let said = stop.said().clone();
            let scratch = self.scratch.clone();
            let paired = Paired { stop, arm: Arm::Single, run: self };
            Comparing::Single(Boxed::new(Answers::searched(&scratch, &said, Moment::Stopping, &among, paired)))
        } else {
            let written = Toml::written(&Comparison::of(self.tree.census(), self.stops));
            let uttered = written.map_err(Failure::Unwritten);
            Comparing::Ended(Ended(uttered.map(|text| Uttered::new(Shown::said(text), Ok(Outcome::Recalled)))))
        }
    }
}

impl Rooting {
    fn rooted(self, planted: Planted) -> Comparing {
        match planted.unread().total().into_inner() {
            0 => Run { tree: planted.tree(), ..self.run }.next(),
            _failed => Comparing::Ended(Ended(Err(Failure::Unbuilt))),
        }
    }
}

impl Grafting {
    fn grafted(self, planted: Planted) -> Comparing {
        let Grafting { stop, single, run } = self;
        let grafted = planted.unread();
        let tree = planted.tree();
        let among = stop.before(&run.history);
        let said = stop.said().clone();
        let scratch = run.scratch.clone();
        let grown = Run { tree: tree.clone(), through: stop.at().clone(), ..run };
        let paired = Paired { stop, arm: Arm::Tree { single, grafted }, run: grown };
        Comparing::Seeking(Boxed::new(Grove::searched(&scratch, &said, Moment::Stopping, &tree, &among, paired)))
    }
}

impl Paired {
    fn answered(self, answers: Answers) -> Comparing {
        match answers.judge(self.stop.said(), &self.run.scratch) {
            Some(judge) => Comparing::Judging(Boxed::new(Judging { judge, answers, paired: self })),
            None => self.judged(answers, &BTreeSet::new(), Unread::none()),
        }
    }

    fn judged(self, answers: Answers, bearers: &BTreeSet<Uuid>, judging: Unread) -> Comparing {
        let Paired { stop, arm, mut run } = self;
        let showing = Showing::of(answers, bearers, judging);
        match arm {
            Arm::Single => {
                let fresh = stop.since(&run.through, &run.history);
                let (tree, scratch) = (run.tree.clone(), run.scratch.clone());
                let grafting = Grafting { stop, single: showing, run };
                Comparing::Growing(Boxed::new(Grove::attached(tree, &fresh, &scratch, grafting)))
            }
            Arm::Tree { single, grafted } => {
                run.stops.push(Stopped::new(stop.at().clone(), stop.said().clone(), single, showing.and(grafted)));
                run.next()
            }
        }
    }
}

#[steps]
impl Paired {
    #[asks(judge: Prompt)]
    pub fn judging(answers: Answers, paired: Paired, judge: Result<Reply, Unanswered<Unreplied>>) -> Comparing {
        let bearers = judge.as_ref().ignoring(Ignored::Unreplied).and_then(|reply| answers.bearers(reply));
        let unread = Unread::none().counted(judge, bearers.as_ref());
        paired.judged(answers, &bearers.unwrap_or_default(), unread)
    }
}
