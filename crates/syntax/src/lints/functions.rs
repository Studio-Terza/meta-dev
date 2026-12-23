use std::collections::BTreeSet;
use std::sync::Arc;

use file_ports::Text;

use crate::claims::{Kind, Mark, Relation};
use crate::finding::Finding;
use crate::known::Known;
use crate::named::Named;
use crate::program::Program;
use crate::resolved::{Id, Resolved, Row};
use crate::rule::Rule;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct Functions;

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Stray {
    #[strum(to_string = "fn {0}", message = "make it an associated function or a method")]
    Free(Text),
    #[strum(
        to_string = "fn {0} is a macro that is no derive",
        message = "make it a trait derive, #[proc_macro_derive], whose helper attributes carry what the macro reads"
    )]
    Expanding(Text),
    #[strum(to_string = "type {0} renames a type", message = "name the type itself, or make the alias a newtype")]
    Renaming(Text),
}

impl Functions {
    pub(crate) fn judged(program: &Program, _: &[Arc<Package>]) -> Vec<Finding> {
        let graph = &program.graph;
        let held = |row: &&Row| graph.item(row.object).mark();
        let holds: Vec<(&Row, Option<Mark>)> = graph.stated(Relation::Holds).map(|row| (row, held(&row))).collect();
        let asked = |mark: &Option<Mark>| matches!(mark, Some(Mark::Tested | Mark::Expanding | Mark::Deriving));
        let entered: BTreeSet<Id> =
            holds.iter().filter(|(_row, mark)| asked(mark)).map(|(row, _)| row.subject).collect();
        let declared = graph.stated(Relation::Declares).filter(|row| {
            let (above, named) = (graph.item(row.subject), graph.item(row.object));
            let main = Named::from(named).known() == Some(Known::Main);
            above.kind() == Kind::Module && named.kind() == Kind::Term && !entered.contains(&row.object) && !main
        });
        let free = declared.map(|row| {
            Functions::finding(graph, row, Rule::NoFreeFns, &Stray::Free(Text::from(graph.item(row.object))))
        });
        let marked = holds.iter().filter_map(|(row, mark)| {
            let item = || Text::from(graph.item(row.subject));
            match mark {
                Some(Mark::Expanding) => {
                    Some(Functions::finding(graph, row, Rule::DerivesOnly, &Stray::Expanding(item())))
                }
                Some(Mark::Renaming) => {
                    Some(Functions::finding(graph, row, Rule::HiddenTypes, &Stray::Renaming(item())))
                }
                _ => None,
            }
        });
        free.chain(marked).collect()
    }

    fn finding(graph: &Resolved, row: &Row, rule: Rule, stray: &Stray) -> Finding {
        row.line.found(stray).in_file(rule, &graph.filing(row.file).path)
    }
}
