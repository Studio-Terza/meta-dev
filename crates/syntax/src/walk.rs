use std::sync::Arc;

use rayon::prelude::*;
use syn::Macro;
use syn::visit::{self, Visit};

use crate::budget::{Budget, TestBudget};

use crate::claims::{Claimed, Claims, Read};
use crate::expansion::{Expansion, Phase};
use crate::finding::{Finding, Findings};
use crate::hooks::{Descent, Expanded, Hooks, nodes};
use crate::lint::{Fact, Judge, Lint};
use crate::lints::{
    BareOutcomes, DerivedTables, DerivesOnly, DisjointedPipelines, ExpressionFlow, HandDisplay, HandMachines,
    HandMeasures, HiddenTypes, ManualIteration, MarkerHomes, ModuleCycles, NamedLifetimes, NoComments, NoDyn,
    NoFreeFns, NoTestOnlyApi, OneEdge, PipelineFacts, PortCells, PortClaims, PortModel, ProcessStarters,
    PublicApiTests, PublicSurface, QueryFacts, RealAdapters, StoreQueries, TargetOptouts, TestPaths, TraitBoundParams,
    TypeShape, VecOutParams,
};
use crate::model::Invoked;
use crate::resolved::Resolved;
use crate::source::Source;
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
}

impl<Walked> Pausable<Walked> {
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
            State::PausedAt(at) => self.state = if at == depth { State::Awake } else { self.state },
        }
    }

    fn chose(&mut self, hook: impl FnOnce(&mut Walked) -> Expanded) -> Option<Expanded> {
        self.active().map(|_awake| hook(&mut self.lint))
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
        let mut walker = Walker { lineup: Lineup::admitted(source), depth: 0 };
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
    (entered $lineup:expr, [$($lint:ident: $kind:ty => $fact:ty),* $(,)?], $hook:ident, $depth:expr, $node:expr) => {
        $($lineup.$lint.entered($depth, |lint| Hooks::$hook(lint, $node.into()));)*
    };
    (left $lineup:expr, [$($lint:ident: $kind:ty => $fact:ty),* $(,)?], $hook:ident $left:ident, $depth:expr, $node:expr) => {
        $($lineup.$lint.left($depth, |lint| Hooks::$left(lint, $node.into()));)*
    };
}

macro_rules! lineup {
    (
        $life:lifetime
        [$($lint:ident: $kind:ty => $fact:ty),* $(,)?]
        [$($report:ident: $told:ty => $gathered:ty),* $(,)?]
    ) => {
        #[derive(Debug)]
        pub(crate) struct Lineup<$life> {
            $($lint: Pausable<$kind>,)*
            $($report: Pausable<$told>,)*
        }

        #[derive(Clone, Copy, Debug)]
        struct Chosen {
            $($lint: Option<Expanded>,)*
            $($report: Option<Expanded>,)*
        }

        pipeline::measured! {
            #[derive(Debug)]
            pub(crate) struct Facts {
                pub claimed: Claimed,
                $(pub $lint: $fact,)*
                $(pub $report: $gathered,)*
            }
        }

        impl<$life> Lineup<$life> {
            fn admitted(source: &$life Source) -> Lineup<$life> {
                Lineup {
                    $($lint: Pausable::admitted(<$kind as Lint<$life>>::new(source)),)*
                    $($report: Pausable::admitted(<$told as Lint<$life>>::new(source)),)*
                }
            }

            pub(crate) fn facts(self, source: &$life Source) -> Facts {
                let Lineup { $($lint,)* $($report,)* } = self;
                let held = [$($lint.lint.claimed(source),)* $($report.lint.claimed(source),)*];
                let claims = Claims::of(held.into_iter().flat_map(Claims::into_held));
                let read = Read::of(source.place());
                let own = source.own_crate();
                let claimed = Claimed::at(source.shown(), &source.package().crate_name(), read, own, claims);
                Facts {
                    claimed,
                    $($lint: $lint.lint.fact(source),)*
                    $($report: $report.lint.fact(source),)*
                }
            }

            fn headlines() -> Vec<&'static str> {
                vec![$(<$kind as Lint<$life>>::HEADLINE),*]
            }

            fn awake(&self) -> Option<State> {
                [$(self.$lint.active(),)* $(self.$report.active(),)*].into_iter().flatten().next()
            }

            fn chose(&mut self, invocation: &Macro) -> Chosen {
                Chosen {
                    $($lint: self.$lint.chose(|lint| Hooks::macro_called(lint, invocation.into())),)*
                    $($report: self.$report.chose(|lint| Hooks::macro_called(lint, invocation.into())),)*
                }
            }

            fn held(&mut self, depth: usize, chosen: Chosen, phase: Phase) {
                $(self.$lint.held(depth, chosen.$lint.and_then(|choice| phase.admitted(choice)));)*
                $(self.$report.held(depth, chosen.$report.and_then(|choice| phase.admitted(choice)));)*
            }

            fn released(&mut self, depth: usize) {
                $(self.$lint.left(depth, |_| {});)*
                $(self.$report.left(depth, |_| {});)*
            }
        }

        impl Facts {
            pub(crate) fn resolved(&self) -> Resolved<'_> {
                Resolved::of(&self.claimed)
            }

            pub(crate) fn judged<$life>(resolved: &Resolved<'_>, packages: &$life [Arc<Package>]) -> Vec<Finding> {
                let judges = [$(Judge::of::<$kind>(),)*];
                judges.par_iter().flat_map_iter(|judge| judge.judged(resolved, packages)).collect()
            }

            pub(crate) fn findings<$life>(self, packages: &$life [Arc<Package>]) -> Vec<Finding> {
                let Facts { $($lint,)* .. } = self;
                let held = [$(Fact::findings($lint, packages),)* Fact::findings(TargetOptouts::default(), packages)];
                held.into_iter().flatten().collect()
            }
        }

        impl Chosen {
            fn wanting(self, phase: Phase) -> Option<Expanded> {
                [$(self.$lint.and_then(|choice| phase.admitted(choice)),)* $(self.$report.and_then(|choice| phase.admitted(choice)),)*]
                    .into_iter()
                    .flatten()
                    .next()
            }
        }
    };
}

macro_rules! walker {
    (
        $life:lifetime;
        lints $lints:tt
        reports $reports:tt
        hooks $hooks:tt
        nodes [$($visit:ident($node:ty) $hook:ident $left:ident),* $(,)?]
        gated [$($gated_visit:ident($gated_node:ty) $gated_hook:ident $gated_left:ident),* $(,)?]
    ) => {
        lineup!($life $lints $reports);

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
                        dispatched!(entered walker.lineup, $lints, $hook, depth, node);
                        dispatched!(entered walker.lineup, $reports, $hook, depth, node);
                        walker.lineup.awake().map_or_default(|_awake| visit::$visit(walker, node));
                        dispatched!(left walker.lineup, $lints, $hook $left, depth, node);
                        dispatched!(left walker.lineup, $reports, $hook $left, depth, node);
                    });
                }
            )*

            $(
                fn $gated_visit(&mut self, node: &'ast $gated_node) {
                    self.deeper(|walker, depth| {
                        dispatched!(entered walker.lineup, $lints, $gated_hook, depth, node);
                        dispatched!(entered walker.lineup, $reports, $gated_hook, depth, node);
                        walker.lineup.awake().map_or_default(|_awake| visit::$gated_visit(walker, node));
                        dispatched!(left walker.lineup, $lints, $gated_hook $gated_left, depth, node);
                        dispatched!(left walker.lineup, $reports, $gated_hook $gated_left, depth, node);
                    });
                }
            )*

            fn visit_macro(&mut self, node: &'ast Macro) {
                let chosen = self.lineup.chose(node);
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
        public_surface: PublicSurface<'file> => Findings,
        public_api_tests: PublicApiTests<'file> => Findings,
        no_test_only_api: NoTestOnlyApi<'file> => Findings,
        bare_outcomes: BareOutcomes<'file> => Findings,
        no_dyn: NoDyn => Findings,
        derives_only: DerivesOnly => Findings,
        derived_tables: DerivedTables => Findings,
        hidden_types: HiddenTypes => Findings,
        real_adapters: RealAdapters<'file> => Findings,
        module_cycles: ModuleCycles<'file> => Findings,
        hand_measures: HandMeasures => Findings,
        hand_display: HandDisplay => Findings,
        hand_machines: HandMachines => Findings,
        port_cells: PortCells => Findings,
        marker_homes: MarkerHomes<'file> => Findings,
        port_model: PortModel<'file> => Findings,
        port_claims: PortClaims => Findings,
        one_edge: OneEdge<'file> => Findings,
        trait_bound_params: TraitBoundParams<'file> => Findings,
        test_paths: TestPaths => Findings,
        test_budget: TestBudget => Budget,
    ]
    reports [
        disjointed_pipelines: DisjointedPipelines<'file> => PipelineFacts,
        store_queries: StoreQueries => QueryFacts,
    ]
});
