use std::sync::Arc;

use claims::Kind;
use file_ports::Text;
use graph::{Author, Program, Resolved, Slot};
use workspace::Package;

use crate::boundary::{Boundary, Side};
use crate::finding::Finding;
use crate::rule::Rule;

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
pub(crate) enum ForeignLeaves {
    #[strum(
        to_string = "{above} names {leaf}, a type we do not own",
        message = "take or give one of our own types; a port wraps the foreign one in the single field of a newtype, and only the newtype's constructor and the foreign interface's own signatures name it"
    )]
    Leaf { above: Text, leaf: Text },
}

impl ForeignLeaves {
    pub(crate) fn judged(program: &Program, packages: &[Arc<Package>]) -> Vec<Finding> {
        let graph = &program.graph;
        let boundary = Boundary::of(graph, packages);
        let own = graph.slots().iter().filter(|slot| boundary.slotted(slot) == Side::Own);
        own.flat_map(|slot| ForeignLeaves::found(graph, slot)).collect()
    }

    fn found(graph: &Resolved, slot: &Slot) -> Vec<Finding> {
        let leaves = slot.types().filter(|typed| typed.within.is_empty()).flat_map(|typed| &typed.leaf.held);
        let typed = leaves.filter(|held| graph.item(**held).kind() == Kind::Type);
        let leaked = typed.filter(|held| graph.author(**held) == Author::Theirs).map(|held| ForeignLeaves::Leaf {
            above: Text::from(graph.item(slot.above)),
            leaf: Text::from(graph.item(*held)),
        });
        let path = &graph.filing(slot.file).path;
        leaked.map(|leaf| Rule::ForeignLeaves.found(path, slot.line, &leaf)).collect()
    }
}
