use pipeline::{Gathered, Measure};
use rayon::prelude::*;

use crate::claims::{Anchor, Claim, Claimed, Claims, Filed, Kind, Mark, Relation};
use crate::finding::Line;
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::{Lint, Telling};
use crate::model::{Block, Macro, Module, Path, Restricted, Spelling, Taken, Use, UseLeaf};
use crate::resolved::Filing;
use crate::resolving::Resolving;
use crate::source::{Opened, Source};

#[derive(Debug)]
pub(crate) struct Bodies<'file> {
    source: &'file Source,
    opened: Opened<'file>,
    within: Vec<Within>,
    claims: Gathered<Claim>,
}

#[derive(Clone, Copy, Debug)]
struct Within;

#[derive(Debug)]
pub(crate) struct Speech {
    pub filing: Filing,
    pub claims: Vec<Claim>,
}

#[derive(Debug)]
pub(crate) struct Spoken(Vec<Speech>);

impl Bodies<'_> {
    fn naming(&self, spelling: &Spelling) -> Option<Claim> {
        let reached = self.opened.spelling(spelling.rooting, &spelling.names)?;
        let object = self.source.item(Kind::Term, &reached.names);
        let naming = Relation::Names(Anchor::Written(reached.writing));
        Some(Claim::new(self.opened.item(Kind::Module, &[]), naming, object, spelling.line))
    }

    fn binding(&self, item: Use<'_>, leaf: &UseLeaf<'_>) -> Option<Claim> {
        let named = self.naming(&leaf.spelling(item))?;
        let anchor = named.relation.anchor()?;
        let alias = match leaf.taken {
            Taken::Whole => named.subject.marking(Mark::UsedWhole),
            Taken::Named => self.opened.item(Kind::Term, &[leaf.bound()?.text()]),
        };
        Some(Claim { subject: alias, relation: Relation::Binds(anchor), ..named })
    }

    fn uttered(&mut self, claims: Vec<Claim>) {
        let within = self.within.last().map(|_body| claims);
        self.claims.gathering(within.unwrap_or_default());
    }
}

impl Hooks for Bodies<'_> {
    const READS: Nodes = Nodes::of(&[Node::Module, Node::Block, Node::Use, Node::Path, Node::Restricted, Node::Macro]);

    fn module(&mut self, module: Module<'_>) -> Descent {
        self.opened.entered(module);
        Descent::Into
    }

    fn left_module(&mut self, _: Module<'_>) {
        self.opened.left();
    }

    fn block(&mut self, _: Block<'_>) -> Descent {
        self.within.joining(vec![Within]);
        Descent::Into
    }

    fn left_block(&mut self, _: Block<'_>) {
        self.within.pop();
    }

    fn import(&mut self, item: Use<'_>) -> Descent {
        let bound = item.leaves().iter().filter_map(|leaf| self.binding(item, leaf)).collect();
        self.uttered(bound);
        Descent::Over
    }

    fn path(&mut self, path: Path<'_>) -> Descent {
        let qualified = Some(Spelling::from(path)).filter(|spelling| spelling.names.len() > 1);
        let named = qualified.and_then(|spelling| self.naming(&spelling));
        self.uttered(Vec::from_iter(named));
        Descent::Into
    }

    fn restricted(&mut self, _: Restricted<'_>) -> Descent {
        Descent::Over
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Surface
    }
}

impl<'file> Lint<'file> for Bodies<'file> {
    const HEADLINE: &'static str = "what a body names, read beside the graph";

    fn new(source: &'file Source) -> Bodies<'file> {
        let opened = source.opened();
        let declared = source.states(Relation::Declares, opened.item(Kind::Module, &[]), Line::default());
        Bodies { source, opened, within: Vec::new(), claims: Gathered::from_iter([declared]) }
    }
}

impl<'file> Telling<'file> for Bodies<'file> {
    type Fact = Claimed;

    fn fact(self, source: &'file Source) -> Claimed {
        source.claimed(Claims::of(self.claims))
    }
}

impl Spoken {
    pub(crate) fn of(bodies: &Claimed, outside: &Resolving) -> Spoken {
        let files: Vec<Filed<'_>> = bodies.files().collect();
        let within = outside.within(&files);
        let speeches = files.par_iter().map(|filed| {
            let stated = within.stated(filed).into_iter();
            Speech {
                filing: Filing::of(filed),
                claims: stated.filter(|claim| claim.relation.anchor().is_some()).collect(),
            }
        });
        Spoken(speeches.collect())
    }

    pub(crate) fn heard(&self) -> impl Iterator<Item = &Speech> {
        self.0.iter()
    }
}
