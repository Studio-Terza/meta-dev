use proc_macro2::Ident;
use syn::UseTree;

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
    pub(crate) fn of_tree(tree: &'tree UseTree) -> Vec<UseLeaf<'tree>> {
        UseLeaf::under(&[], tree)
    }

    pub(crate) fn path(&self) -> &[&'tree Ident] {
        &self.path
    }

    pub(crate) fn end(&self) -> UseEnd<'tree> {
        self.end
    }

    fn under(path: &[&'tree Ident], tree: &'tree UseTree) -> Vec<UseLeaf<'tree>> {
        let leaf = |end| vec![UseLeaf { path: path.to_vec(), end }];
        match tree {
            UseTree::Path(segment) => {
                let longer: Vec<&'tree Ident> = path.iter().copied().chain([&segment.ident]).collect();
                UseLeaf::under(&longer, &segment.tree)
            }
            UseTree::Group(group) => group.items.iter().flat_map(|item| UseLeaf::under(path, item)).collect(),
            UseTree::Name(name) => leaf(UseEnd { original: Some(&name.ident), bound: Some(&name.ident) }),
            UseTree::Rename(rename) => leaf(UseEnd { original: Some(&rename.ident), bound: Some(&rename.rename) }),
            UseTree::Glob(_) => leaf(UseEnd::default()),
        }
    }
}
