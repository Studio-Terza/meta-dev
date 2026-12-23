use std::sync::Arc;

use graph::Program;
use thread_ports::Spread;
use variant_ports::Enumerated;
use workspace::Package;

use crate::bare_outcomes::BareOutcomes;
use crate::crate_splits::CrateSplits;
use crate::finding::{Finding, Findings};
use crate::foreign_leaves::ForeignLeaves;
use crate::functions::Functions;
use crate::habits::Habits;
use crate::marker_homes::MarkerHomes;
use crate::module_cycles::ModuleCycles;
use crate::no_spills::NoSpills;
use crate::one_edge::OneEdge;
use crate::parsed_values::ParsedValues;
use crate::port_claims::PortClaims;
use crate::port_model::PortModel;
use crate::public_surface::PublicSurface;
use crate::real_adapters::RealAdapters;
use crate::target_optouts::TargetOptouts;
use crate::test_budget::TestBudget;
use crate::trait_bound_params::TraitBoundParams;
use crate::unread_sources::UnreadSources;

#[derive(strum::VariantArray, Clone, Copy, Debug)]
pub enum Judge {
    BareOutcomes,
    CrateSplits,
    ForeignLeaves,
    Functions,
    Habits,
    MarkerHomes,
    ModuleCycles,
    NoSpills,
    OneEdge,
    ParsedValues,
    PortClaims,
    PortModel,
    PublicSurface,
    RealAdapters,
    TargetOptouts,
    TestBudget,
    TraitBoundParams,
    UnreadSources,
}

impl Judge {
    #[must_use]
    pub fn found(program: &Program, packages: &[Arc<Package>]) -> Findings {
        let judged = Judge::every().spread(|judge| judge.judged(program, packages));
        judged.into_iter().flatten().collect()
    }

    fn judged(self, program: &Program, packages: &[Arc<Package>]) -> Vec<Finding> {
        match self {
            Judge::BareOutcomes => BareOutcomes::judged(program, packages),
            Judge::CrateSplits => CrateSplits::judged(program, packages),
            Judge::ForeignLeaves => ForeignLeaves::judged(program, packages),
            Judge::Functions => Functions::judged(program, packages),
            Judge::Habits => Habits::judged(program, packages),
            Judge::MarkerHomes => MarkerHomes::judged(program, packages),
            Judge::ModuleCycles => ModuleCycles::judged(program, packages),
            Judge::NoSpills => NoSpills::judged(program, packages),
            Judge::OneEdge => OneEdge::judged(program, packages),
            Judge::ParsedValues => ParsedValues::judged(program, packages),
            Judge::PortClaims => PortClaims::judged(program, packages),
            Judge::PortModel => PortModel::judged(program, packages),
            Judge::PublicSurface => PublicSurface::judged(program, packages),
            Judge::RealAdapters => RealAdapters::judged(program, packages),
            Judge::TargetOptouts => TargetOptouts::judged(program, packages),
            Judge::TestBudget => TestBudget::judged(program, packages),
            Judge::TraitBoundParams => TraitBoundParams::judged(program, packages),
            Judge::UnreadSources => UnreadSources::judged(program, packages),
        }
    }
}
