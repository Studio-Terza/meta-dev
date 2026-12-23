mod bare_outcomes;
mod foreign_leaves;
mod functions;
mod habits;
mod marker_homes;
mod module_cycles;
mod no_spills;
mod one_edge;
mod parsed_values;
mod port_claims;
mod port_model;
mod public_surface;
mod real_adapters;
mod target_optouts;
mod test_budget;
mod trait_bound_params;

use std::sync::Arc;

use rayon::prelude::*;
use variant_ports::Enumerated;

use crate::finding::{Finding, Findings};
use crate::lints::bare_outcomes::BareOutcomes;
use crate::lints::foreign_leaves::ForeignLeaves;
use crate::lints::functions::Functions;
use crate::lints::habits::Habits;
use crate::lints::marker_homes::MarkerHomes;
use crate::lints::module_cycles::ModuleCycles;
use crate::lints::no_spills::NoSpills;
use crate::lints::one_edge::OneEdge;
use crate::lints::parsed_values::ParsedValues;
use crate::lints::port_claims::PortClaims;
use crate::lints::port_model::PortModel;
use crate::lints::public_surface::PublicSurface;
use crate::lints::real_adapters::RealAdapters;
use crate::lints::target_optouts::TargetOptouts;
use crate::lints::test_budget::TestBudget;
use crate::lints::trait_bound_params::TraitBoundParams;
use crate::program::Program;
use crate::workspace::Package;

#[derive(strum::VariantArray, Clone, Copy, Debug)]
pub(crate) enum Judge {
    BareOutcomes,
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
}

impl Judge {
    pub(crate) fn found(program: &Program, packages: &[Arc<Package>]) -> Findings {
        let judged: Vec<Vec<Finding>> =
            Judge::every().into_par_iter().map(|judge| judge.judged(program, packages)).collect();
        judged.into_iter().flatten().collect()
    }

    fn judged(self, program: &Program, packages: &[Arc<Package>]) -> Vec<Finding> {
        match self {
            Judge::BareOutcomes => BareOutcomes::judged(program, packages),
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
        }
    }
}
