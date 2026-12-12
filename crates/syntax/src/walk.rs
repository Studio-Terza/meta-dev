use std::sync::Arc;

use rayon::prelude::*;
use syn::visit::{self, Visit};
use syn::{Macro, MetaList};

use crate::afforded::Afforded;
use crate::budget::{Budget, TestBudget};

use crate::claims::{Claimed, Claims, Read};
use crate::expansion::{Assigned, Expansion, Phase};
use crate::finding::{Finding, Findings};
use crate::hooks::{Descent, Expanded, Hooks, Node, nodes};
use crate::lint::{Fact, Graph, Judge, Lint, Telling};
use crate::lints::{
    BareOutcomes, BareValues, DerivedTables, DerivesOnly, ExpressionFlow, HandDisplay, HandMachines, HandMeasures,
    HiddenTypes, ManualIteration, MarkerHomes, ModuleCycles, NamedLifetimes, NoComments, NoDyn, NoFreeFns,
    NoTestOnlyApi, OneEdge, PortCells, PortClaims, PortModel, ProcessStarters, PublicApiTests, PublicSurface,
    QueryFacts, RealAdapters, StoreQueries, TargetOptouts, TestOnlyFacts, TestPaths, TraitBoundParams, TypeShape,
    VecOutParams,
};
use crate::model::Invoked;
use crate::resolved::Resolved;
use crate::source::Source;
use crate::spent::{Spent, Stage};
use crate::workspace::Package;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Awake,
    PausedAt(usize),
}

#[derive(Debug)]
pub(crate) struct Pausable<Lint> {
    lint: Lint,
    state: State,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reading {
    Open,
    Shut(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Barring {
    Open,
    Shut,
}

#[derive(Debug)]
pub(crate) struct Walker<'file> {
    lineup: Lineup<'file>,
    depth: usize,
    reading: Reading,
}

impl Reading {
    fn open(self) -> Option<Reading> {
        Some(self).filter(|read| *read == Reading::Open)
    }

    fn turned(self, depth: usize, barring: Barring) -> Reading {
        match (self, barring) {
            (Reading::Open, Barring::Shut) => Reading::Shut(depth),
            (Reading::Shut(at), Barring::Open) => {
                Some(at).filter(|held| *held == depth).map_or(self, |_same| Reading::Open)
            }
            (Reading::Open, Barring::Open) | (Reading::Shut(_), Barring::Shut) => self,
        }
    }
}

impl<Walked: Hooks> Pausable<Walked> {
    fn admitted(lint: Walked) -> Pausable<Walked> {
        Pausable { lint, state: State::Awake }
    }

    fn active(&self) -> Option<State> {
        Some(self.state).filter(|state| *state == State::Awake)
    }

    fn entered(&mut self, depth: usize, hook: impl FnOnce(&mut Walked) -> Descent) {
        let over = self.active().map(|_awake| hook(&mut self.lint)).filter(|descent| *descent == Descent::Over);
        self.state = over.map_or(self.state, |_| State::PausedAt(depth));
    }

    fn left(&mut self, depth: usize, hook: impl FnOnce(&mut Walked)) {
        match self.state {
            State::Awake => hook(&mut self.lint),
            State::PausedAt(_at) => self.woke(depth),
        }
    }

    fn woke(&mut self, depth: usize) {
        let paused = match self.state {
            State::Awake => None,
            State::PausedAt(at) => Some(at),
        };
        let same = paused.filter(|at| *at == depth);
        self.state = same.map_or(self.state, |_same| State::Awake);
    }

    fn chose(&mut self, hook: impl FnOnce(&mut Walked) -> Expanded) -> Option<Expanded> {
        let read = Walked::READS.reads(Node::Macro);
        self.active().map(|_awake| read.map_or(Expanded::INHERITED, |_read| hook(&mut self.lint)))
    }

    fn held(&mut self, depth: usize, wanted: Option<Expanded>) {
        let unwanted = match wanted {
            Some(_wanted) => None,
            None => self.active(),
        };
        self.state = unwanted.map_or(self.state, |_awake| State::PausedAt(depth));
    }
}

impl<'file> Walker<'file> {
    pub(crate) fn walked(source: &'file Source, file: &syn::File) -> Lineup<'file> {
        let mut walker = Walker { lineup: Lineup::admitted(source), depth: 0, reading: Reading::Open };
        walker.visit_file(file);
        walker.lineup
    }

    pub(crate) fn headlines() -> Vec<&'static str> {
        Lineup::headlines().into_iter().chain([TargetOptouts::HEADLINE]).collect()
    }

    fn deeper(&mut self, walk: impl FnOnce(&mut Self, usize)) {
        let outer = self.depth;
        self.depth = outer + 1;
        walk(self, self.depth);
        self.depth = outer;
    }
}

macro_rules! dispatched {
    (entered $lineup:expr, [$($lint:ident: $kind:ty => $fact:ty),* $(,)?],
        $read:ident $hook:ident, $depth:expr, $node:expr) => {
        let _dispatched = [(), $(
            match const { <$kind as Hooks>::READS.reads(Node::$read).is_some() } {
                true => $lineup.$lint.entered($depth, |lint| Hooks::$hook(lint, $node.into())),
                false => (),
            },
        )*];
    };
    (left $lineup:expr, [$($lint:ident: $kind:ty => $fact:ty),* $(,)?],
        $read:ident $left:ident, $depth:expr, $node:expr) => {
        let _dispatched = [(), $(
            match const { <$kind as Hooks>::READS.reads(Node::$read).is_some() } {
                true => $lineup.$lint.left($depth, |lint| Hooks::$left(lint, $node.into())),
                false => (),
            },
        )*];
    };
    (stating entered $lineup:expr, [$($lint:ident: $kind:ty),* $(,)?],
        $read:ident $hook:ident, $depth:expr, $node:expr) => {
        let _dispatched = [(), $(
            match const { <$kind as Hooks>::READS.reads(Node::$read).is_some() } {
                true => $lineup.$lint.entered($depth, |lint| Hooks::$hook(lint, $node.into())),
                false => (),
            },
        )*];
    };
    (stating left $lineup:expr, [$($lint:ident: $kind:ty),* $(,)?],
        $read:ident $left:ident, $depth:expr, $node:expr) => {
        let _dispatched = [(), $(
            match const { <$kind as Hooks>::READS.reads(Node::$read).is_some() } {
                true => $lineup.$lint.left($depth, |lint| Hooks::$left(lint, $node.into())),
                false => (),
            },
        )*];
    };
}

macro_rules! lineup {
    (
        $life:lifetime
        [$($lint:ident: $kind:ty => $fact:ty),* $(,)?]
        [$($graphed:ident: $reads:ty => $stated:ty),* $(,)?]
        [$($stating:ident: $states:ty),* $(,)?]
        [$($report:ident: $told:ty => $gathered:ty),* $(,)?]
        [$($judge:ty),* $(,)?]
    ) => {
        #[derive(Debug)]
        pub(crate) struct Lineup<$life> {
            $($lint: Pausable<$kind>,)*
            $($graphed: Pausable<$reads>,)*
            $($stating: Pausable<$states>,)*
            $($report: Pausable<$told>,)*
        }

        #[derive(Clone, Copy, Debug)]
        struct Chosen {
            $($lint: Option<Expanded>,)*
            $($graphed: Option<Expanded>,)*
            $($stating: Option<Expanded>,)*
            $($report: Option<Expanded>,)*
        }

        pipeline::measured! {
            #[derive(Debug)]
            pub(crate) struct Facts {
                pub claimed: Claimed,
                $(pub $lint: $fact,)*
                $(pub $graphed: $stated,)*
                $(pub $report: $gathered,)*
            }
        }

        impl<$life> Lineup<$life> {
            fn admitted(source: &$life Source) -> Lineup<$life> {
                Lineup {
                    $($lint: Pausable::admitted(<$kind as Lint<$life>>::new(source)),)*
                    $($graphed: Pausable::admitted(<$reads as Lint<$life>>::new(source)),)*
                    $($stating: Pausable::admitted(<$states as Lint<$life>>::new(source)),)*
                    $($report: Pausable::admitted(<$told as Lint<$life>>::new(source)),)*
                }
            }

            pub(crate) fn facts(self, source: &$life Source, spent: &mut Spent) -> Facts {
                let Lineup { $($lint,)* $($graphed,)* $($stating,)* $($report,)* } = self;
                let held = spent.timed(Stage::State, || {
                    [$(Graph::claimed(&$graphed.lint, source),)* $(Graph::claimed(&$stating.lint, source),)*]
                });
                spent.timed(Stage::Claim, || {
                    let claims = Claims::of(held.into_iter().flat_map(Claims::into_held));
                    let read = Read::of(source.place());
                    let own = source.own_crate();
                    let claimed = Claimed::at(source.shown(), &source.package().crate_name(), read, own, claims);
                    Facts {
                        claimed,
                        $($lint: $lint.lint.fact(source),)*
                        $($graphed: $graphed.lint.fact(source),)*
                        $($report: $report.lint.fact(source),)*
                    }
                })
            }

            fn headlines() -> Vec<&'static str> {
                vec![
                    $(<$kind as Lint<$life>>::HEADLINE,)*
                    $(<$reads as Lint<$life>>::HEADLINE,)*
                    $(<$states as Lint<$life>>::HEADLINE,)*
                    $(<$judge>::HEADLINE,)*
                ]
            }

            fn awake(&self) -> Option<State> {
                None
                    $(.or_else(|| self.$lint.active()))*
                    $(.or_else(|| self.$graphed.active()))*
                    $(.or_else(|| self.$stating.active()))*
                    $(.or_else(|| self.$report.active()))*
            }

            fn chose(&mut self, invocation: &Macro) -> Chosen {
                Chosen {
                    $($lint: self.$lint.chose(|lint| Hooks::macro_called(lint, invocation.into())),)*
                    $($graphed: self.$graphed.chose(|lint| Hooks::macro_called(lint, invocation.into())),)*
                    $($stating: self.$stating.chose(|lint| Hooks::macro_called(lint, invocation.into())),)*
                    $($report: self.$report.chose(|lint| Hooks::macro_called(lint, invocation.into())),)*
                }
            }

            fn held(&mut self, depth: usize, chosen: Chosen, phase: Phase) {
                $(self.$lint.held(depth, chosen.$lint.and_then(|choice| phase.admitted(choice)));)*
                $(self.$graphed.held(depth, chosen.$graphed.and_then(|choice| phase.admitted(choice)));)*
                $(self.$stating.held(depth, chosen.$stating.and_then(|choice| phase.admitted(choice)));)*
                $(self.$report.held(depth, chosen.$report.and_then(|choice| phase.admitted(choice)));)*
            }

            fn released(&mut self, depth: usize) {
                $(self.$lint.woke(depth);)*
                $(self.$graphed.woke(depth);)*
                $(self.$stating.woke(depth);)*
                $(self.$report.woke(depth);)*
            }
        }

        impl Facts {
            pub(crate) fn resolved(&self, spent: &mut Spent) -> Resolved {
                Resolved::of(&self.claimed, spent)
            }

            pub(crate) fn judged<$life>(afforded: &Afforded<'_>, packages: &$life [Arc<Package>]) -> Vec<Finding> {
                let judges = [
                    $(Judge::reading(<$reads as Graph<$life>>::judged),)*
                    $(Judge::reading(<$states as Graph<$life>>::judged),)*
                    $(Judge::reading(<$judge>::judged),)*
                ];
                judges.par_iter().flat_map_iter(|judge| judge.judged(afforded, packages)).collect()
            }

            pub(crate) fn findings<$life>(self, packages: &$life [Arc<Package>]) -> Vec<Finding> {
                let Facts { $($lint,)* $($graphed,)* .. } = self;
                let held = [
                    $(Fact::findings($lint, packages),)*
                    $(Fact::findings($graphed, packages),)*
                    Fact::findings(TargetOptouts::default(), packages),
                ];
                held.into_iter().flatten().collect()
            }
        }

        impl Chosen {
            fn wanting(self, phase: Phase) -> Option<Expanded> {
                None
                    $(.or_else(|| self.$lint.and_then(|choice| phase.admitted(choice))))*
                    $(.or_else(|| self.$graphed.and_then(|choice| phase.admitted(choice))))*
                    $(.or_else(|| self.$stating.and_then(|choice| phase.admitted(choice))))*
                    $(.or_else(|| self.$report.and_then(|choice| phase.admitted(choice))))*
            }
        }
    };
}

macro_rules! walker {
    (
        $life:lifetime;
        lints $lints:tt
        graph $graph:tt
        stating $stating:tt
        reports $reports:tt
        judges $judges:tt
        hooks $hooks:tt
        nodes [$($visit:ident($node:ty) $read:ident $hook:ident $left:ident),* $(,)?]
        barrier [$($barred:ident($barred_node:ty) $barred_read:ident $barred_hook:ident $barred_left:ident),* $(,)?]
        gated [
            $($gated_visit:ident($gated_node:ty) $gated_read:ident $gated_hook:ident $gated_left:ident),* $(,)?
        ]
    ) => {
        lineup!($life $lints $graph $stating $reports $judges);

        impl Walker<'_> {
            fn phased(&mut self, chosen: Chosen, phase: Phase, walk: impl FnOnce(&mut Self)) {
                self.deeper(|walker, depth| {
                    walker.lineup.held(depth, chosen, phase);
                    walk(walker);
                    walker.lineup.released(depth);
                });
            }
        }

        impl<'ast, $life> Visit<'ast> for Walker<$life> {
            $(
                fn $visit(&mut self, node: &'ast $node) {
                    self.deeper(|walker, depth| {
                        dispatched!(entered walker.lineup, $lints, $read $hook, depth, node);
                        walker.reading.open().map_or_default(|_open| {
                            dispatched!(entered walker.lineup, $graph, $read $hook, depth, node);
                            dispatched!(stating entered walker.lineup, $stating, $read $hook, depth, node);
                        });
                        dispatched!(entered walker.lineup, $reports, $read $hook, depth, node);
                        walker.lineup.awake().map_or_default(|_awake| visit::$visit(walker, node));
                        dispatched!(left walker.lineup, $lints, $read $left, depth, node);
                        walker.reading.open().map_or_default(|_open| {
                            dispatched!(left walker.lineup, $graph, $read $left, depth, node);
                            dispatched!(stating left walker.lineup, $stating, $read $left, depth, node);
                        });
                        dispatched!(left walker.lineup, $reports, $read $left, depth, node);
                    });
                }
            )*

            $(
                fn $barred(&mut self, node: &'ast $barred_node) {
                    self.deeper(|walker, depth| {
                        dispatched!(entered walker.lineup, $lints, $barred_read $barred_hook, depth, node);
                        walker.reading.open().map_or_default(|_open| {
                            dispatched!(entered walker.lineup, $graph, $barred_read $barred_hook, depth, node);
                            dispatched!(stating entered walker.lineup, $stating, $barred_read $barred_hook, depth, node);
                        });
                        dispatched!(entered walker.lineup, $reports, $barred_read $barred_hook, depth, node);
                        walker.reading = walker.reading.turned(depth, Barring::Shut);
                        walker.lineup.awake().map_or_default(|_awake| visit::$barred(walker, node));
                        walker.reading = walker.reading.turned(depth, Barring::Open);
                        dispatched!(left walker.lineup, $lints, $barred_read $barred_left, depth, node);
                        walker.reading.open().map_or_default(|_open| {
                            dispatched!(left walker.lineup, $graph, $barred_read $barred_left, depth, node);
                            dispatched!(stating left walker.lineup, $stating, $barred_read $barred_left, depth, node);
                        });
                        dispatched!(left walker.lineup, $reports, $barred_read $barred_left, depth, node);
                    });
                }
            )*

            $(
                fn $gated_visit(&mut self, node: &'ast $gated_node) {
                    self.deeper(|walker, depth| {
                        dispatched!(entered walker.lineup, $lints, $gated_read $gated_hook, depth, node);
                        walker.reading.open().map_or_default(|_open| {
                            dispatched!(entered walker.lineup, $graph, $gated_read $gated_hook, depth, node);
                            dispatched!(stating entered walker.lineup, $stating, $gated_read $gated_hook, depth, node);
                        });
                        dispatched!(entered walker.lineup, $reports, $gated_read $gated_hook, depth, node);
                        walker.lineup.awake().map_or_default(|_awake| visit::$gated_visit(walker, node));
                        dispatched!(left walker.lineup, $lints, $gated_read $gated_left, depth, node);
                        walker.reading.open().map_or_default(|_open| {
                            dispatched!(left walker.lineup, $graph, $gated_read $gated_left, depth, node);
                            dispatched!(stating left walker.lineup, $stating, $gated_read $gated_left, depth, node);
                        });
                        dispatched!(left walker.lineup, $reports, $gated_read $gated_left, depth, node);
                    });
                }
            )*

            fn visit_macro(&mut self, node: &'ast Macro) {
                let within = self.reading;
                self.reading = Reading::Open;
                let chosen = self.lineup.chose(node);
                self.reading = within;
                self.emitted(node, chosen);
            }

            fn visit_meta_list(&mut self, node: &'ast MetaList) {
                visit::visit_meta_list(self, node);
                Assigned::of(node).walk(self);
            }
        }

        impl Walker<'_> {
            fn emitted(&mut self, node: &Macro, chosen: Chosen) {
                let invoked = Invoked::of(node);
                let statements = Phase::Statements(invoked);
                chosen.wanting(statements).map_or_default(|_wanted| {
                    let expansion = Expansion::of(node, statements);
                    self.phased(chosen, statements, |walker| expansion.walk(walker));
                });
                let defining = Some(invoked).filter(|invocation| *invocation == Invoked::Defining);
                chosen.wanting(Phase::Substituted).and(defining).map_or_default(|_rules| {
                    let expansion = Expansion::of(node, Phase::Substituted);
                    self.phased(chosen, Phase::Substituted, |walker| expansion.walk(walker));
                });
                chosen.wanting(Phase::Path).map_or_default(|_wanted| {
                    self.phased(chosen, Phase::Path, |walker| visit::visit_macro(walker, node));
                });
            }
        }
    };
}

nodes!(walker {
    'file;
    lints [
        no_comments: NoComments => Findings,
        no_free_fns: NoFreeFns => Findings,
        vec_out_params: VecOutParams => Findings,
        named_lifetimes: NamedLifetimes => Findings,
        type_shape: TypeShape => Findings,
        expression_flow: ExpressionFlow => Findings,
        manual_iteration: ManualIteration => Findings,
        process_starters: ProcessStarters => Findings,
        bare_values: BareValues<'file> => Findings,
        no_dyn: NoDyn => Findings,
        derives_only: DerivesOnly => Findings,
        derived_tables: DerivedTables => Findings,
        hidden_types: HiddenTypes => Findings,
        no_test_only_api: NoTestOnlyApi<'file> => TestOnlyFacts,
        hand_measures: HandMeasures => Findings,
        test_paths: TestPaths => Findings,
        test_budget: TestBudget => Budget,
    ]
    graph [
        public_api_tests: PublicApiTests<'file> => Findings,
        bare_outcomes: BareOutcomes<'file> => Findings,
    ]
    stating [
        public_surface: PublicSurface<'file>,
        real_adapters: RealAdapters<'file>,
        module_cycles: ModuleCycles<'file>,
        hand_display: HandDisplay,
        marker_homes: MarkerHomes<'file>,
        port_claims: PortClaims,
        one_edge: OneEdge<'file>,
    ]
    reports [
        store_queries: StoreQueries => QueryFacts,
    ]
    judges [
        PortCells,
        PortModel,
        HandMachines,
        TraitBoundParams,
    ]
});
