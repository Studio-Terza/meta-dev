use std::sync::Arc;

use pipeline::Measure;
use rayon::prelude::*;
use syn::visit::{self, Visit};
use syn::{File, Macro};

use crate::bodies::Bodies;
use crate::budget::{Budget, TestBudget};
use crate::claims::{Claimed, Claims};
use crate::expansion::{Admission, Expansion, Phase};
use crate::finding::{Finding, Findings};
use crate::hooks::{Descent, Expanded, Hooks, Node, nodes};
use crate::lint::{Fact, Graph, Judge, Lint, Telling};
use crate::lints::{
    BareOutcomes, BareValues, DerivedTables, DerivesOnly, ExpressionFlow, HiddenTypes, MarkerHomes, ModuleCycles,
    NamedLifetimes, NoComments, NoDyn, NoFreeFns, NoSpills, NoTestOnlyApi, OneEdge, ParsedValues, PortClaims,
    PortModel, PublicApiTests, PublicSurface, QueryFacts, RealAdapters, StoreQueries, TargetOptouts, TestOnlyFacts,
    TestPaths, TraitBoundParams, TypeShape,
};
use crate::model::Invoked;
use crate::program::Program;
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

#[derive(Debug)]
pub(crate) struct Walker<'file> {
    lineup: Lineup<'file>,
    depth: usize,
    shut: Option<usize>,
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

    fn held(&mut self, depth: usize, admission: Admission) {
        let unwanted = match admission {
            Admission::Walked => None,
            Admission::Passed => self.active(),
        };
        self.state = unwanted.map_or(self.state, |_awake| State::PausedAt(depth));
    }
}

impl<'file> Walker<'file> {
    pub(crate) fn facts(source: &'file Source, file: &File, spent: &mut Spent) -> Facts {
        let mut walker = Walker { lineup: Lineup::admitted(source), depth: 0, shut: None };
        spent.timed(Stage::Visit, || walker.visit_file(file));
        walker.lineup.facts(source, spent)
    }

    pub(crate) fn headlines() -> Vec<&'static str> {
        Lineup::headlines()
    }

    fn deeper(&mut self, walk: impl FnOnce(&mut Self, usize)) {
        let outer = self.depth;
        self.depth = outer + 1;
        walk(self, self.depth);
        self.depth = outer;
    }

    fn opened(&mut self, hooks: impl FnOnce(&mut Self)) {
        match self.shut {
            Some(_depth) => {}
            None => hooks(self),
        }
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
        [$($hears:ty),* $(,)?]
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

        #[derive(newtype_derive::Measure, Debug, Default)]
        pub(crate) struct Facts {
            pub claimed: Claimed,
            $(pub $lint: $fact,)*
            $(pub $graphed: $stated,)*
            $(pub $report: $gathered,)*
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

            fn facts(self, source: &$life Source, spent: &mut Spent) -> Facts {
                let Lineup { $($lint,)* $($graphed,)* $($stating,)* $($report,)* } = self;
                let held = spent.timed(Stage::State, || {
                    [$(Graph::claimed(&$graphed.lint, source),)* $(Graph::claimed(&$stating.lint, source),)*]
                });
                spent.timed(Stage::Claim, || {
                    Facts {
                        claimed: source.claimed(Claims::total(held)),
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
                    $(<$hears>::HEADLINE,)*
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
                $(self.$lint.held(depth, phase.admits(chosen.$lint));)*
                $(self.$graphed.held(depth, phase.admits(chosen.$graphed));)*
                $(self.$stating.held(depth, phase.admits(chosen.$stating));)*
                $(self.$report.held(depth, phase.admits(chosen.$report));)*
            }

            fn released(&mut self, depth: usize) {
                $(self.$lint.woke(depth);)*
                $(self.$graphed.woke(depth);)*
                $(self.$stating.woke(depth);)*
                $(self.$report.woke(depth);)*
            }
        }

        impl Facts {
            pub(crate) fn resolved(&self, spent: &mut Spent) -> Program {
                Program::of(&self.claimed, &self.bodies, spent)
            }

            pub(crate) fn judged<$life>(program: &Program, packages: &$life [Arc<Package>]) -> Vec<Finding> {
                let judges = [
                    $(Judge::reading(<$reads as Graph<$life>>::judged),)*
                    $(Judge::reading(<$states as Graph<$life>>::judged),)*
                    $(Judge::reading(<$judge>::judged),)*
                ];
                let hearers = [$(Judge::reading(<$hears>::heard),)*];
                let read = judges.par_iter().flat_map_iter(|judge| judge.judged(&program.graph, packages));
                read.chain(hearers.par_iter().flat_map_iter(|judge| judge.judged(program, packages))).collect()
            }

            pub(crate) fn findings<$life>(self, packages: &$life [Arc<Package>]) -> Findings {
                let Facts { $($lint,)* $($graphed,)* .. } = self;
                Findings::total([
                    $(Fact::findings($lint, packages),)*
                    $(Fact::findings($graphed, packages),)*
                ])
            }
        }

        impl Chosen {
            fn admitted(self, phase: Phase) -> Admission {
                let every = [
                    $(self.$lint,)*
                    $(self.$graphed,)*
                    $(self.$stating,)*
                    $(self.$report,)*
                ];
                let mut admitted = every.into_iter().map(|chosen| phase.admits(chosen));
                admitted.find(|admission| *admission == Admission::Walked).unwrap_or(Admission::Passed)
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
        hearing $hearing:tt
        hooks $hooks:tt
        nodes [$($visit:ident($node:ty) $read:ident $hook:ident $left:ident),* $(,)?]
        barrier [$($barred:ident($barred_node:ty) $barred_read:ident $barred_hook:ident $barred_left:ident),* $(,)?]
        gated [
            $($gated_visit:ident($gated_node:ty) $gated_read:ident $gated_hook:ident $gated_left:ident),* $(,)?
        ]
    ) => {
        lineup!($life $lints $graph $stating $reports $judges $hearing);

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
                        walker.opened(|walker| {
                            dispatched!(entered walker.lineup, $graph, $read $hook, depth, node);
                            dispatched!(stating entered walker.lineup, $stating, $read $hook, depth, node);
                        });
                        dispatched!(entered walker.lineup, $reports, $read $hook, depth, node);
                        walker.lineup.awake().map_or_default(|_awake| visit::$visit(walker, node));
                        dispatched!(left walker.lineup, $lints, $read $left, depth, node);
                        walker.opened(|walker| {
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
                        walker.opened(|walker| {
                            dispatched!(entered walker.lineup, $graph, $barred_read $barred_hook, depth, node);
                            dispatched!(stating entered walker.lineup, $stating, $barred_read $barred_hook, depth, node);
                        });
                        dispatched!(entered walker.lineup, $reports, $barred_read $barred_hook, depth, node);
                        walker.shut = walker.shut.or(Some(depth));
                        walker.lineup.awake().map_or_default(|_awake| visit::$barred(walker, node));
                        walker.shut = walker.shut.filter(|at| *at != depth);
                        dispatched!(left walker.lineup, $lints, $barred_read $barred_left, depth, node);
                        walker.opened(|walker| {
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
                        walker.opened(|walker| {
                            dispatched!(entered walker.lineup, $graph, $gated_read $gated_hook, depth, node);
                            dispatched!(stating entered walker.lineup, $stating, $gated_read $gated_hook, depth, node);
                        });
                        dispatched!(entered walker.lineup, $reports, $gated_read $gated_hook, depth, node);
                        walker.lineup.awake().map_or_default(|_awake| visit::$gated_visit(walker, node));
                        dispatched!(left walker.lineup, $lints, $gated_read $gated_left, depth, node);
                        walker.opened(|walker| {
                            dispatched!(left walker.lineup, $graph, $gated_read $gated_left, depth, node);
                            dispatched!(stating left walker.lineup, $stating, $gated_read $gated_left, depth, node);
                        });
                        dispatched!(left walker.lineup, $reports, $gated_read $gated_left, depth, node);
                    });
                }
            )*

            fn visit_macro(&mut self, node: &'ast Macro) {
                let chosen = self.lineup.chose(node);
                self.emitted(node, chosen);
            }
        }

        impl Walker<'_> {
            fn emitted(&mut self, node: &Macro, chosen: Chosen) {
                let invoked = Invoked::of(node);
                let expanding = match invoked {
                    Invoked::Defining => vec![Phase::Statements(invoked), Phase::Substituted],
                    Invoked::Calling => vec![Phase::Statements(invoked)],
                };
                let every = expanding.into_iter().chain([Phase::Path]);
                let walked = every.filter(|phase| chosen.admitted(*phase) == Admission::Walked);
                let _phased: usize = walked
                    .map(|phase| {
                        self.phased(chosen, phase, |walker| match phase {
                            Phase::Statements(_) | Phase::Substituted => Expansion::of(node, phase).walk(walker),
                            Phase::Path => visit::visit_macro(walker, node),
                        });
                    })
                    .count();
            }
        }
    };
}

nodes!(walker {
    'file;
    lints [
        no_comments: NoComments => Findings,
        no_free_fns: NoFreeFns => Findings,
        named_lifetimes: NamedLifetimes => Findings,
        type_shape: TypeShape => Findings,
        expression_flow: ExpressionFlow => Findings,
        bare_values: BareValues<'file> => Findings,
        no_dyn: NoDyn => Findings,
        derives_only: DerivesOnly => Findings,
        derived_tables: DerivedTables => Findings,
        hidden_types: HiddenTypes => Findings,
        no_test_only_api: NoTestOnlyApi<'file> => TestOnlyFacts,
        test_paths: TestPaths => Findings,
        test_budget: TestBudget => Budget,
    ]
    graph [
        public_api_tests: PublicApiTests<'file> => Findings,
    ]
    stating [
        public_surface: PublicSurface<'file>,
        real_adapters: RealAdapters<'file>,
        module_cycles: ModuleCycles<'file>,
        marker_homes: MarkerHomes<'file>,
        port_claims: PortClaims,
        one_edge: OneEdge<'file>,
    ]
    reports [
        store_queries: StoreQueries => QueryFacts,
        bodies: Bodies<'file> => Claimed,
    ]
    judges [
        BareOutcomes,
        TraitBoundParams,
        NoSpills,
        ParsedValues,
        TargetOptouts,
    ]
    hearing [
        PortModel,
        PortClaims,
    ]
});
