use std::iter;
use std::ops::ControlFlow;

use proc_macro2::Ident;
use syn::UseTree;

#[derive(Debug)]
struct Under<'tree> {
    path: Vec<&'tree Ident>,
    tree: &'tree UseTree,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct UseEnd<'tree> {
    pub original: Option<&'tree Ident>,
    pub bound: Option<&'tree Ident>,
}

#[derive(Debug)]
pub(crate) struct UseLeaf<'tree> {
    path: Vec<&'tree Ident>,
    end: UseEnd<'tree>,
}

impl<'tree> UseLeaf<'tree> {
    pub(crate) fn of_tree(root: &'tree UseTree) -> Vec<UseLeaf<'tree>> {
        let start = (vec![Under { path: Vec::new(), tree: root }], Vec::new());
        let walked = iter::repeat(()).try_fold(start, |(mut pending, mut leaves), ()| {
            let Some(Under { path, tree }) = pending.pop() else { return ControlFlow::Break(leaves) };
            let ended = |end| (Vec::new(), Some(end));
            let (deeper, end): (Vec<Under<'tree>>, Option<UseEnd<'tree>>) = match tree {
                UseTree::Path(segment) => {
                    let longer: Vec<&'tree Ident> = path.iter().copied().chain([&segment.ident]).collect();
                    (vec![Under { path: longer, tree: &segment.tree }], None)
                }
                UseTree::Group(group) => {
                    (group.items.iter().rev().map(|item| Under { path: path.clone(), tree: item }).collect(), None)
                }
                UseTree::Name(name) => ended(UseEnd { original: Some(&name.ident), bound: Some(&name.ident) }),
                UseTree::Rename(rename) => ended(UseEnd { original: Some(&rename.ident), bound: Some(&rename.rename) }),
                UseTree::Glob(_) => ended(UseEnd::default()),
            };
            pending.extend(deeper);
            leaves.extend(end.map(|bound| UseLeaf { path, end: bound }));
            ControlFlow::Continue((pending, leaves))
        });
        match walked {
            ControlFlow::Break(leaves) | ControlFlow::Continue((_, leaves)) => leaves,
        }
    }

    pub(crate) fn path(&self) -> &[&'tree Ident] {
        &self.path
    }

    pub(crate) fn end(&self) -> UseEnd<'tree> {
        self.end
    }
}
