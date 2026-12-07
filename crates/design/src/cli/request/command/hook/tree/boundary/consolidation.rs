use std::collections::{BTreeMap, BTreeSet};
use std::ops::Not;

use design_messages::Said;
use newtype::{Ours, Wrapping};
use transcript_ports::{Body, Instant, Uuid};

use claude_ports::{Long, Model, Reply};
use console_ports::Shown;

use super::super::super::answers::{Overruling, Replied};
use super::{Entry, Label, Level, Node, NodeId, Number, Outlined, Placing, Standing, Task, Tree};
use crate::cli::Count;
use crate::cli::request::Place;

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum Operation {
    Merge { into: NodeId, from: Vec<NodeId> },
    Split { node: NodeId, into: Vec<Part> },
    Move { node: NodeId, under: Option<NodeId> },
    Link { ideal: NodeId, governs: Vec<NodeId> },
    Supersede { older: Number, newer: Number },
    Done { node: NodeId },
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Part {
    label: Label,
    quotes: Vec<Number>,
}

#[derive(Clone, Debug)]
struct Piece {
    label: Label,
    quotes: Vec<Uuid>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    Unknown,
    Unfiling,
    Cycling,
    Emptying,
}

#[derive(Debug)]
pub struct Applied {
    pub tree: Tree,
    pub rejected: Vec<Rejection>,
    pub crossing: Vec<Operation>,
}

#[derive(Clone, Debug)]
pub struct Pass {
    numbered: Vec<Uuid>,
    seen: BTreeMap<NodeId, Count>,
    long: Long,
}

#[derive(Clone, Debug)]
pub struct Whole {
    long: Long,
}

#[derive(Ours, Debug, serde::Serialize)]
struct Shelved {
    id: NodeId,
    level: Level,
    under: Option<NodeId>,
    label: Label,
    standing: Standing,
    messages: Vec<Entry>,
}

#[derive(Ours, Debug, serde::Serialize)]
struct Named {
    id: NodeId,
    label: Label,
}

#[derive(Ours, Debug, serde::Serialize)]
struct Local {
    nodes: Vec<Shelved>,
    ideals: Vec<Named>,
    highs: Vec<Named>,
    done: Vec<Label>,
}

#[derive(Ours, Debug, serde::Serialize)]
struct Placed {
    tree: Vec<Outlined>,
    proposed: Vec<Moved>,
}

#[derive(Ours, Debug, serde::Serialize)]
struct Moved {
    node: NodeId,
    under: Option<NodeId>,
}

impl Tree {
    pub fn dirty(&self) -> Vec<NodeId> {
        self.nodes
            .iter()
            .filter(|node| node.settled != Some(Count::new(node.quotes.len())))
            .map(|node| node.id)
            .collect()
    }

    pub fn passes(&self, history: &[Said], done: &[Label], scratch: &Place) -> Vec<Pass> {
        let parents: BTreeSet<Option<NodeId>> =
            self.dirty().into_iter().filter_map(|id| self.node(id).map(|node| node.under)).collect();
        parents.into_iter().map(|parent| self.pass(parent, history, done, scratch)).collect()
    }

    fn pass(&self, parent: Option<NodeId>, history: &[Said], done: &[Label], scratch: &Place) -> Pass {
        let above = parent.and_then(|id| self.node(id));
        let members: Vec<&Node> =
            above.into_iter().chain(self.nodes.iter().filter(|node| node.under == parent)).collect();
        let filed: BTreeSet<&Uuid> = members.iter().flat_map(|node| node.quotes.iter()).collect();
        let said: Vec<&Said> = history.iter().filter(|said| filed.contains(AsRef::<Uuid>::as_ref(*said))).collect();
        let numbered: Vec<Uuid> = said.iter().map(|each| AsRef::<Uuid>::as_ref(*each).clone()).collect();
        let entry = |uuid: &Uuid| {
            let position = numbered.iter().position(|known| known == uuid)?;
            let body = said.get(position).map(|each| AsRef::<Body>::as_ref(*each).clone())?;
            Some(Entry { n: Number(position.checked_add(1)?), body })
        };
        let shelved = members.iter().map(|node| Shelved {
            id: node.id,
            level: node.level,
            under: node.under,
            label: node.label.clone(),
            standing: node.standing,
            messages: node.quotes.iter().filter_map(entry).collect(),
        });
        let named = |level: Level| {
            let kept = self.nodes.iter().filter(move |node| node.level == level);
            kept.map(|node| Named { id: node.id, label: node.label.clone() }).collect()
        };
        let local = Local {
            nodes: shelved.collect(),
            ideals: named(Level::Ideal),
            highs: named(Level::High),
            done: done.to_vec(),
        };
        let long = Long::new(&Task::Consolidating.said(&local).read(), Model::Sonnet, scratch.inner());
        let seen = members.iter().map(|node| (node.id, Count::new(node.quotes.len()))).collect();
        Pass { numbered, seen, long }
    }

    pub fn whole(&self, crossing: &[Operation], scratch: &Place) -> Option<Whole> {
        let proposed: Vec<Moved> = crossing
            .iter()
            .filter_map(|operation| match operation {
                Operation::Move { node, under } => Some(Moved { node: *node, under: *under }),
                Operation::Merge { .. }
                | Operation::Split { .. }
                | Operation::Link { .. }
                | Operation::Supersede { .. }
                | Operation::Done { .. } => None,
            })
            .collect();
        proposed.first()?;
        let placed = Placed { tree: self.outline(), proposed };
        Some(Whole { long: Long::new(&Task::Placing.said(&placed).read(), Model::Sonnet, scratch.inner()) })
    }

    #[must_use]
    pub fn placed(self, operations: Vec<Operation>, history: &[Said]) -> Applied {
        operations
            .into_iter()
            .fold(Applied::kept(self), |applied, operation| applied.applied(operation, &[], history, Reach::Whole))
    }

    fn stamped(self, pass: Option<&Pass>) -> Tree {
        let fresh = |node: &Node| node.settled.is_none() && pass.is_some();
        let nodes = self
            .nodes
            .into_iter()
            .map(|node| {
                let seen = pass.and_then(|read| read.seen.get(&node.id)).copied();
                let settled = seen.or_else(|| fresh(&node).then(|| Count::new(node.quotes.len()))).or(node.settled);
                Node { settled, ..node }
            })
            .collect();
        Tree { nodes, ..self }
    }

    fn lineage_of(&self, id: NodeId) -> Option<Vec<NodeId>> {
        let up = |at: &NodeId| self.node(*at).and_then(|node| node.under);
        let chain: Vec<NodeId> = std::iter::successors(Some(id), up).take(self.nodes.len().saturating_add(1)).collect();
        (chain.len() <= self.nodes.len()).then_some(chain)
    }

    fn top(&self, id: NodeId) -> Option<NodeId> {
        self.lineage_of(id)?.last().copied()
    }

    fn rooted(self) -> Result<Tree, Rejection> {
        let dangling = self.nodes.iter().any(|node| node.under.is_some_and(|parent| self.node(parent).is_none()));
        let cycling = self.nodes.iter().any(|node| self.lineage_of(node.id).is_none());
        if dangling || cycling { Err(Rejection::Cycling) } else { Ok(self) }
    }

    fn empty(&self) -> BTreeSet<NodeId> {
        self.nodes
            .iter()
            .filter(|node| node.quotes.is_empty() || node.label.inner().chars().next().is_none())
            .map(|node| node.id)
            .collect()
    }

    fn next_id(&self) -> NodeId {
        let highest = self.nodes.iter().map(|node| node.id.0).max().unwrap_or(0);
        NodeId(highest.saturating_add(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    Local,
    Whole,
}

impl Applied {
    pub fn kept(tree: Tree) -> Applied {
        Applied { tree, rejected: Vec::new(), crossing: Vec::new() }
    }

    #[must_use]
    pub fn passed(self, pass: &Pass, operations: Option<Vec<Operation>>, history: &[Said]) -> Applied {
        let read = operations.as_ref().map(|_listed| pass);
        let applied = operations
            .into_iter()
            .flatten()
            .fold(self, |applied, operation| applied.applied(operation, &pass.numbered, history, Reach::Local));
        Applied { tree: applied.tree.stamped(read), ..applied }
    }

    fn applied(self, operation: Operation, numbered: &[Uuid], history: &[Said], reach: Reach) -> Applied {
        let before = &self.tree;
        let crossing = match (&operation, reach) {
            (Operation::Move { node, under }, Reach::Local) => {
                let from = before.top(*node);
                let to = under.and_then(|parent| before.top(parent));
                under.is_some() && from != to
            }
            (Operation::Move { .. }, Reach::Whole)
            | (
                Operation::Merge { .. }
                | Operation::Split { .. }
                | Operation::Link { .. }
                | Operation::Supersede { .. }
                | Operation::Done { .. },
                _,
            ) => false,
        };
        if crossing {
            let deferred = self.crossing.into_iter().chain([operation]).collect();
            Applied { crossing: deferred, ..self }
        } else {
            match before.clone().operated(&operation, numbered, history).and_then(|after| after.checked(before)) {
                Ok(after) => Applied { tree: after, ..self },
                Err(rejection) => self.rejecting(rejection),
            }
        }
    }

    fn rejecting(self, rejection: Rejection) -> Applied {
        Applied { rejected: self.rejected.into_iter().chain([rejection]).collect(), ..self }
    }
}

impl Tree {
    fn checked(self, before: &Tree) -> Result<Tree, Rejection> {
        let kept = self.filed();
        let unfiled = before.filed().into_iter().any(|uuid| kept.contains(uuid).not());
        let emptied = self.empty().difference(&before.empty()).next().is_some();
        let unfiling = if unfiled { Err(Rejection::Unfiling) } else { Ok(self) };
        let rooted = unfiling.and_then(Tree::rooted);
        rooted.and_then(|sound| if emptied { Err(Rejection::Emptying) } else { Ok(sound) })
    }

    fn operated(self, operation: &Operation, numbered: &[Uuid], history: &[Said]) -> Result<Tree, Rejection> {
        let known = |id: &NodeId| self.node(*id).is_some();
        match operation {
            Operation::Merge { into, from } => {
                let all = known(into) && from.iter().all(known) && from.contains(into).not();
                let inside = from.iter().any(|gone| self.subtree(*gone).iter().any(|node| node.id == *into));
                match (all && from.is_empty().not(), inside) {
                    (false, _) => Err(Rejection::Unknown),
                    (true, true) => Err(Rejection::Cycling),
                    (true, false) => Ok(self.merged(*into, from)),
                }
            }
            Operation::Split { node, into } => {
                let parent = self.node(*node).ok_or(Rejection::Unknown)?.clone();
                let resolved: Option<Vec<Piece>> = into
                    .iter()
                    .map(|part| {
                        let quotes: Option<Vec<Uuid>> =
                            part.quotes.iter().map(|n| numbered.get(n.0.checked_sub(1)?).cloned()).collect();
                        quotes
                            .filter(|taken| taken.iter().all(|uuid| parent.quotes.contains(uuid)))
                            .map(|taken| Piece { label: part.label.clone(), quotes: taken })
                    })
                    .collect();
                Ok(self.split(&parent, resolved.ok_or(Rejection::Unknown)?))
            }
            Operation::Move { node, under } => {
                let placed = known(node) && under.is_none_or(|parent| known(&parent));
                if placed { Ok(self.moved(*node, *under)) } else { Err(Rejection::Unknown) }
            }
            Operation::Link { ideal, governs } => {
                let found = self.node(*ideal).filter(|node| node.level == Level::Ideal).cloned();
                let ruling = found.filter(|_ideal| governs.iter().all(known)).ok_or(Rejection::Unknown)?;
                Ok(self.linked(&ruling, governs))
            }
            Operation::Supersede { older, newer } => {
                let lookup = |n: &Number| numbered.get(n.0.checked_sub(1)?).cloned();
                let at = |uuid: &Uuid| {
                    history
                        .iter()
                        .find(|said| AsRef::<Uuid>::as_ref(*said) == uuid)
                        .map(|said| AsRef::<Instant>::as_ref(said).clone())
                };
                let ordered = |old: &Uuid, new: &Uuid| at(old).zip(at(new)).is_some_and(|(early, late)| early < late);
                let pair = lookup(older).zip(lookup(newer)).filter(|(old, new)| ordered(old, new));
                let (old, new) = pair.ok_or(Rejection::Unknown)?;
                Ok(self.overruling(Overruling { older: old, newer: new }))
            }
            Operation::Done { node } => {
                if known(node) {
                    Ok(self.finished(*node))
                } else {
                    Err(Rejection::Unknown)
                }
            }
        }
    }

    fn merged(self, into: NodeId, from: &[NodeId]) -> Tree {
        let gone = |id: &NodeId| from.contains(id);
        let gathered: Vec<Uuid> =
            self.nodes.iter().filter(|node| gone(&node.id)).flat_map(|node| node.quotes.clone()).collect();
        let nodes = self
            .nodes
            .into_iter()
            .filter(|node| gone(&node.id).not())
            .map(|node| {
                let under = node.under.map(|parent| if gone(&parent) { into } else { parent });
                let governs = node.governs.iter().map(|ruled| if gone(ruled) { into } else { *ruled }).fold(
                    Vec::new(),
                    |kept: Vec<NodeId>, ruled| {
                        if kept.contains(&ruled) { kept } else { kept.into_iter().chain([ruled]).collect() }
                    },
                );
                let quotes = if node.id == into {
                    gathered.iter().fold(node.quotes.clone(), |kept, uuid| {
                        if kept.contains(uuid) { kept } else { kept.into_iter().chain([uuid.clone()]).collect() }
                    })
                } else {
                    node.quotes.clone()
                };
                let settled = (node.id == into).then(|| Count::new(quotes.len())).or(node.settled);
                Node { under, quotes, settled, governs, ..node }
            })
            .collect();
        Tree { nodes, ..self }
    }

    fn split(self, parent: &Node, parts: Vec<Piece>) -> Tree {
        let taken: BTreeSet<Uuid> = parts.iter().flat_map(|piece| piece.quotes.iter().cloned()).collect();
        let level = match parent.level {
            Level::Ideal => Level::Ideal,
            Level::High => Level::Feature,
            Level::Feature | Level::Impl => Level::Impl,
        };
        let first = self.next_id().0;
        let children: Vec<Node> = parts
            .into_iter()
            .zip(first..)
            .map(|(Piece { label, quotes }, id)| {
                let settled = Some(Count::new(quotes.len()));
                Node { settled, ..Node::fresh(NodeId(id), Placing { level, under: Some(parent.id) }, label, quotes) }
            })
            .collect();
        let nodes = self
            .nodes
            .into_iter()
            .map(|node| {
                if node.id == parent.id {
                    let quotes: Vec<Uuid> =
                        node.quotes.iter().filter(|uuid| taken.contains(*uuid).not()).cloned().collect();
                    let settled = Some(Count::new(quotes.len()));
                    Node { quotes, settled, ..node }
                } else {
                    node
                }
            })
            .chain(children)
            .collect();
        Tree { nodes, ..self }
    }

    fn moved(self, id: NodeId, under: Option<NodeId>) -> Tree {
        let nodes =
            self.nodes.into_iter().map(|node| if node.id == id { Node { under, ..node } } else { node }).collect();
        Tree { nodes, ..self }
    }

    fn linked(self, ideal: &Node, governs: &[NodeId]) -> Tree {
        let nodes = self
            .nodes
            .into_iter()
            .map(|node| {
                if node.id == ideal.id {
                    let fresh = governs
                        .iter()
                        .filter(|ruled| node.governs.contains(ruled).not())
                        .copied()
                        .collect::<Vec<NodeId>>();
                    Node { governs: node.governs.iter().copied().chain(fresh).collect(), ..node }
                } else {
                    node
                }
            })
            .collect();
        Tree { nodes, ..self }
    }

    fn overruling(self, overruling: Overruling) -> Tree {
        let known = self.overruled.contains(&overruling);
        let overruled = self.overruled.iter().cloned().chain(known.not().then_some(overruling)).collect();
        Tree { overruled, ..self }
    }

    fn finished(self, id: NodeId) -> Tree {
        let nodes = self
            .nodes
            .into_iter()
            .map(|node| if node.id == id { Node { standing: Standing::Done, ..node } } else { node })
            .collect();
        Tree { nodes, ..self }
    }
}

impl Pass {
    pub fn long(&self) -> &Long {
        &self.long
    }

    pub fn operations(reply: &Reply) -> Option<Vec<Operation>> {
        Replied::new(reply).listed()
    }
}

impl Whole {
    pub fn long(self) -> Long {
        self.long
    }
}

impl Rejection {
    pub fn shown(rejected: &[Rejection]) -> Shown {
        let count = |kind: Rejection| rejected.iter().filter(|each| **each == kind).count();
        Shown::said(format!(
            "rejected {} unknown, {} unfiling, {} cycling, {} emptying",
            count(Rejection::Unknown),
            count(Rejection::Unfiling),
            count(Rejection::Cycling),
            count(Rejection::Emptying)
        ))
    }
}
