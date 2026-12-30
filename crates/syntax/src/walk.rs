use std::sync::Arc;

use pipeline::Measure;
use syn::Macro;
use syn::visit::{self, Visit};

use crate::budget::{Budget, TestBudget};
use crate::expansion::{Expansion, Phase};
use crate::finding::Findings;
use crate::hooks::{Descent, Expanded, Hooks, Node, nodes};
use crate::judged::Judged;
use crate::lint::{Fact, Lint, Telling};
use crate::lints::{
    BareOutcomes, BareValues, DerivedTables, DerivesOnly, ExpressionFlow, HandMeasures, HiddenTypes, ManualIteration,
    NamedLifetimes, NoComments, NoDyn, NoFreeFns, NoTestOnlyApi, PrivateFields, ProcessStarters, PublicApiTests,
    QueryFacts, StoreQueries, TargetOptouts, TestPaths, TypeShape, VecOutParams,
};
use crate::model::Invoked;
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
}

impl<Walked: Hooks> Pausable<Walked> {
    fn admitted(lint: Walked) -> Pausable<Walked> {
        Pausable { lint, state: State::Awake }
    }

    fn descending(&self) -> Descent {
        match self.state {
            State::Awake => Descent::Into,
            State::PausedAt(_at) => Descent::Over,
        }
    }

    fn entered(&mut self, depth: usize, hook: impl FnOnce(&mut Walked) -> Descent) {
        let over = match self.state {
            State::Awake => Some(hook(&mut self.lint)).filter(|descent| *descent == Descent::Over),
            State::PausedAt(_at) => None,
        };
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
        match self.state {
            State::Awake => Some(hook(&mut self.lint)),
            State::PausedAt(_at) => None,
        }
    }

    fn held(&mut self, depth: usize, wanted: Option<Expanded>) {
        self.state = match (wanted, self.state) {
            (None, State::Awake) => State::PausedAt(depth),
            (Some(_), _) | (None, State::PausedAt(_)) => self.state,
        };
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
    (entered $lineup:expr, [$($lint:ident: $kind:ty => $fact:ty),* $(,)?],
        $read:ident $hook:ident, $depth:expr, $node:expr) => {
        let _dispatched = [(), $(
            match <$kind as Hooks>::READS.contains(&Node::$read) {
                true => $lineup.$lint.entered($depth, |lint| Hooks::$hook(lint, $node.into())),
                false => (),
            },
        )*];
    };
    (left $lineup:expr, [$($lint:ident: $kind:ty => $fact:ty),* $(,)?],
        $read:ident $left:ident, $depth:expr, $node:expr) => {
        let _dispatched = [(), $(
            match <$kind as Hooks>::READS.contains(&Node::$read) {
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
                $($lint: $fact,)*
                $($report: $gathered,)*
            }
        }

        impl<$life> Lineup<$life> {
            fn admitted(source: &$life Source) -> Lineup<$life> {
                Lineup {
                    $($lint: Pausable::admitted(<$kind as Lint<$life>>::new(source)),)*
                    $($report: Pausable::admitted(<$told as Lint<$life>>::new(source)),)*
                }
            }

            pub(crate) fn facts(self, source: &$life Source, spent: &mut Spent) -> Facts {
                let Lineup { $($lint,)* $($report,)* } = self;
                spent.timed(Stage::Claim, || Facts {
                    $($lint: $lint.lint.fact(source),)*
                    $($report: $report.lint.fact(source),)*
                })
            }

            fn headlines() -> Vec<&'static str> {
                vec![$(<$kind as Lint<$life>>::HEADLINE,)*]
            }

            fn descending(&self) -> Descent {
                let wanted = [$(self.$lint.descending(),)* $(self.$report.descending(),)*];
                wanted.into_iter().find(|descent| *descent == Descent::Into).unwrap_or(Descent::Over)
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
                $(self.$lint.woke(depth);)*
                $(self.$report.woke(depth);)*
            }
        }

        impl Facts {
            pub(crate) fn judged<$life>(self, packages: &$life [Arc<Package>]) -> Judged {
                let Facts { $($lint,)* $($report,)* } = self;
                let held = [$(Fact::findings($lint, packages),)*];
                let audited = packages.iter().map(|package| package.audited());
                let findings = Findings::total(held.into_iter().chain(audited));
                Judged::total([Judged::found(findings), $(Judged::from($report),)*])
            }
        }

        impl Chosen {
            fn wanting(self, phase: Phase) -> Option<Phase> {
                let chosen = [$(self.$lint,)* $(self.$report,)*];
                chosen.into_iter().flatten().find_map(|choice| phase.admitted(choice)).map(|_choice| phase)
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
        nodes [$($visit:ident($node:ty) $read:ident $hook:ident $left:ident),* $(,)?]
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
                        dispatched!(entered walker.lineup, $lints, $read $hook, depth, node);
                        dispatched!(entered walker.lineup, $reports, $read $hook, depth, node);
                        match walker.lineup.descending() {
                            Descent::Into => visit::$visit(walker, node),
                            Descent::Over => {}
                        }
                        dispatched!(left walker.lineup, $lints, $read $left, depth, node);
                        dispatched!(left walker.lineup, $reports, $read $left, depth, node);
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
                let statements = Phase::Statements(Invoked::of(node));
                chosen.wanting(statements).map_or_default(|_wanted| {
                    let expansion = Expansion::of(node);
                    self.phased(chosen, statements, |walker| expansion.walk(walker));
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
        process_starters: ProcessStarters<'file> => Findings,
        bare_values: BareValues<'file> => Findings,
        no_dyn: NoDyn => Findings,
        private_fields: PrivateFields => Findings,
        derives_only: DerivesOnly => Findings,
        derived_tables: DerivedTables => Findings,
        hidden_types: HiddenTypes => Findings,
        no_test_only_api: NoTestOnlyApi<'file> => Findings,
        hand_measures: HandMeasures<'file> => Findings,
        test_paths: TestPaths => Findings,
        test_budget: TestBudget => Budget,
        public_api_tests: PublicApiTests<'file> => Findings,
        bare_outcomes: BareOutcomes => Findings,
    ]
    reports [
        store_queries: StoreQueries => QueryFacts,
    ]
});
