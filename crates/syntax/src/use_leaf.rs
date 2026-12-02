use std::iter;

use proc_macro2::Ident;
use syn::UseTree;

#[derive(Debug)]
struct Under<'tree> {
    path: Vec<&'tree Ident>,
    tree: &'tree UseTree,
}

impl<'tree> Under<'tree> {
    fn deeper(&self) -> Vec<Under<'tree>> {
        match self.tree {
            UseTree::Path(segment) => {
                let longer: Vec<&'tree Ident> = self.path.iter().copied().chain([&segment.ident]).collect();
                vec![Under { path: longer, tree: &segment.tree }]
            }
            UseTree::Group(group) => {
                group.items.iter().map(|item| Under { path: self.path.clone(), tree: item }).collect()
            }
            UseTree::Name(_) | UseTree::Rename(_) | UseTree::Glob(_) => Vec::new(),
        }
    }

    fn leaf(self) -> Option<UseLeaf<'tree>> {
        let end = match self.tree {
            UseTree::Name(name) => UseEnd { original: Some(&name.ident), bound: Some(&name.ident) },
            UseTree::Rename(rename) => UseEnd { original: Some(&rename.ident), bound: Some(&rename.rename) },
            UseTree::Glob(_) => UseEnd::default(),
            UseTree::Path(_) | UseTree::Group(_) => return None,
        };
        Some(UseLeaf { path: self.path, end })
    }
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
        let levels = iter::successors(Some(vec![Under { path: Vec::new(), tree: root }]), |level| {
            let deeper: Vec<Under<'tree>> = level.iter().flat_map(Under::deeper).collect();
            match deeper.as_slice() {
                [] => None,
                [_, ..] => Some(deeper),
            }
        });
        levels.flatten().filter_map(Under::leaf).collect()
    }

    pub(crate) fn path(&self) -> &[&'tree Ident] {
        &self.path
    }

    pub(crate) fn end(&self) -> UseEnd<'tree> {
        self.end
    }
}
