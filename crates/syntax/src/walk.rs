use std::sync::Arc;

use syn::Macro;
use syn::visit::{self, Visit};

use crate::budget::{Budget, TestBudget};
use crate::expansion::{Expansion, Phase};
use crate::finding::{Finding, Findings};
use crate::gate::Gate;
use crate::hooks::{Descent, Expanded, Hook, Hooks, nodes};
use crate::lint::{Fact, Lint, Reads};
use crate::lints::{
    AdapterFacts, ApiFacts, BareOutcomes, BoundFacts, CallCycles, CallFacts, ClaimFacts, DerivedTables,
    DisjointedPipelines, DisplayFacts, EdgeFacts, ExpressionFlow, ForeignFacts, HandDisplay, HandMachines,
    HandMeasures, HiddenLoops, HiddenTypes, HomeFacts, ManualIteration, MarkerHomes, ModuleCycles, ModuleFacts,
    NamedLifetimes, NoComments, NoDyn, NoFreeFns, NoTestOnlyApi, OneEdge, OutcomeFacts, PipelineFacts, PortCells,
    PortClaims, PortModel, ProcessStarters, PublicApiTests, PublicSurface, QueryFacts, RealAdapters, StoreQueries,
    SurfaceFacts, TargetOptouts, TestOnlyFacts, TestPaths, TraitBoundParams, TypeShape, VecOutParams,
};
use crate::model::Invoked;
use crate::source::Source;
use crate::workspace::Package;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Awake,
    PausedAt(usize),
    Off,
}

#[derive(Debug)]
pub(crate) struct Pausable<Lint> {
    lint: Lint,
    state: State,
    reads: Reads,
}

#[derive(Debug)]
pub(crate) struct Walker<'file> {
    lineup: Lineup<'file>,
    depth: usize,
}

impl<Walked> Pausable<Walked> {
    fn admitted(lint: Walked, reads: Reads, source: &Source) -> Pausable<Walked> {
        let state = reads.admits(source).map_or(State::Off, |_admitted| State::Awake);
        Pausable { lint, state, reads }
    }

    fn woken(self) -> Option<Walked> {
        self.active().map(|_awake| self.lint)
    }

    fn active(&self) -> Option<State> {
        Some(self.state).filter(|state| *state == State::Awake)
    }

    fn entered(&mut self, depth: usize, hook: impl FnOnce(&mut Walked) -> Descent) {
        let over = self.active().map(|_awake| hook(&mut self.lint)).filter(|descent| *descent == Descent::Over);
        self.state = over.map_or(self.state, |_| State::PausedAt(depth));
    }

    fn gated(&mut self, depth: usize, gate: Gate, hook: impl FnOnce(&mut Walked) -> Descent) {
        let skipped = self.reads.skipping(gate).and(self.active());
        match skipped {
            Some(_awake) => self.state = State::PausedAt(depth),
            None => self.entered(depth, hook),
        }
    }

    fn left(&mut self, depth: usize, hook: impl FnOnce(&mut Walked)) {
        match self.state {
            State::Awake => hook(&mut self.lint),
            State::PausedAt(at) => self.state = if at == depth { State::Awake } else { self.state },
            State::Off => {}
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
    pub(crate) fn walked(source: &'file Source, file: &syn::File) -> Facts {
        let mut walker = Walker { lineup: Lineup::admitted(source), depth: 0 };
        walker.visit_file(file);
        walker.lineup.facts(source)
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
        $(
            if const { matches!(<$kind as Hooks>::HOOKED.$hook, Hook::Written) } {
                $lineup.$lint.entered($depth, |lint| Hooks::$hook(lint, $node.into()));
            }
        )*
    };
    (left $lineup:expr, [$($lint:ident: $kind:ty => $fact:ty),* $(,)?], $hook:ident $left:ident, $depth:expr, $node:expr) => {
        $(
            if const {
                matches!(
                    (<$kind as Hooks>::HOOKED.$hook, <$kind as Hooks>::HOOKED.$left),
                    (Hook::Written, _) | (_, Hook::Written)
                )
            } {
                $lineup.$lint.left($depth, |lint| Hooks::$left(lint, $node.into()));
            }
        )*
    };
    (gated $lineup:expr, [$($lint:ident: $kind:ty => $fact:ty),* $(,)?], $hook:ident $left:ident, $gate:expr, $depth:expr, $node:expr) => {
        $(
            if let (Hook::Written, _, _) | (_, Hook::Written, _) | (_, _, Some(_)) =
                (<$kind as Hooks>::HOOKED.$hook, <$kind as Hooks>::HOOKED.$left, $lineup.$lint.reads.skipping($gate))
            {
                $lineup.$lint.gated($depth, $gate, |lint| Hooks::$hook(lint, $node.into()));
            }
        )*
    };
    (gated_left $lineup:expr, [$($lint:ident: $kind:ty => $fact:ty),* $(,)?], $hook:ident $left:ident, $gate:expr, $depth:expr, $node:expr) => {
        $(
            if let (Hook::Written, _, _) | (_, Hook::Written, _) | (_, _, Some(_)) =
                (<$kind as Hooks>::HOOKED.$hook, <$kind as Hooks>::HOOKED.$left, $lineup.$lint.reads.skipping($gate))
            {
                $lineup.$lint.left($depth, |lint| Hooks::$left(lint, $node.into()));
            }
        )*
    };
}

macro_rules! lineup {
    (
        $life:lifetime
        [$($lint:ident: $kind:ty => $fact:ty),* $(,)?]
        [$($report:ident: $told:ty => $gathered:ty),* $(,)?]
    ) => {
        #[derive(Debug)]
        struct Lineup<$life> {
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
                $(pub $lint: $fact,)*
                $(pub $report: $gathered,)*
            }
        }

        impl<$life> Lineup<$life> {
            fn admitted(source: &$life Source) -> Lineup<$life> {
                Lineup {
                    $($lint: Pausable::admitted(
                        <$kind as Lint<$life>>::new(source),
                        <$kind as Lint<$life>>::READS,
                        source,
                    ),)*
                    $($report: Pausable::admitted(
                        <$told as Lint<$life>>::new(source),
                        <$told as Lint<$life>>::READS,
                        source,
                    ),)*
                }
            }

            fn facts(self, source: &$life Source) -> Facts {
                let Lineup { $($lint,)* $($report,)* } = self;
                Facts {
                    $($lint: $lint.woken().map_or_default(|lint| lint.fact(source)),)*
                    $($report: $report.woken().map_or_default(|lint| lint.fact(source)),)*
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
                    $($lint: match <$kind as Hooks>::HOOKED.macro_called {
                        Hook::Written => self.$lint.chose(|lint| Hooks::macro_called(lint, invocation.into())),
                        Hook::Inherited => self.$lint.chose(|_| Expanded::INHERITED),
                    },)*
                    $($report: match <$told as Hooks>::HOOKED.macro_called {
                        Hook::Written => self.$report.chose(|lint| Hooks::macro_called(lint, invocation.into())),
                        Hook::Inherited => self.$report.chose(|_| Expanded::INHERITED),
                    },)*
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
            pub(crate) fn findings(self, packages: &[Arc<Package>]) -> Vec<Finding> {
                let Facts { $($lint,)* .. } = self;
                [$(Fact::findings($lint, packages),)* Fact::findings(TargetOptouts::default(), packages)]
                    .into_iter()
                    .flatten()
                    .collect()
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
                    let gate = Gate::of(&node.attrs);
                    self.deeper(|walker, depth| {
                        dispatched!(gated walker.lineup, $lints, $gated_hook $gated_left, gate, depth, node);
                        dispatched!(gated walker.lineup, $reports, $gated_hook $gated_left, gate, depth, node);
                        walker.lineup.awake().map_or_default(|_awake| visit::$gated_visit(walker, node));
                        dispatched!(gated_left walker.lineup, $lints, $gated_hook $gated_left, gate, depth, node);
                        dispatched!(gated_left walker.lineup, $reports, $gated_hook $gated_left, gate, depth, node);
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
        public_surface: PublicSurface<'file> => SurfaceFacts,
        public_api_tests: PublicApiTests<'file> => ApiFacts,
        no_test_only_api: NoTestOnlyApi<'file> => TestOnlyFacts,
        bare_outcomes: BareOutcomes<'file> => OutcomeFacts,
        no_dyn: NoDyn => Findings,
        derived_tables: DerivedTables => Findings,
        hidden_types: HiddenTypes => Findings,
        real_adapters: RealAdapters<'file> => AdapterFacts,
        module_cycles: ModuleCycles<'file> => ModuleFacts,
        hand_measures: HandMeasures => Findings,
        hand_display: HandDisplay => DisplayFacts,
        hand_machines: HandMachines => Findings,
        port_cells: PortCells => Findings,
        hidden_loops: HiddenLoops => Findings,
        call_cycles: CallCycles<'file> => CallFacts,
        marker_homes: MarkerHomes<'file> => HomeFacts,
        port_model: PortModel<'file> => ForeignFacts,
        port_claims: PortClaims => ClaimFacts,
        one_edge: OneEdge<'file> => EdgeFacts,
        trait_bound_params: TraitBoundParams<'file> => BoundFacts,
        test_paths: TestPaths => Findings,
        store_queries: StoreQueries => QueryFacts,
        test_budget: TestBudget => Budget,
    ]
    reports [
        disjointed_pipelines: DisjointedPipelines<'file> => PipelineFacts,
    ]
});
