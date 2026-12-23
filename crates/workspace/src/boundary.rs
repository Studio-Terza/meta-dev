mod cargo;
mod manifest;

use std::sync::Arc;

use crate::failure::Unfound;
use crate::package::{CrateRoot, Package, Workspace};
use crate::tree::Tree;
use manifest::Manifest;

impl Workspace {
    pub fn found(tree: &Tree) -> Result<Workspace, Unfound> {
        let packages: Vec<Arc<Package>> = Manifest::every(tree)?.into_iter().map(Arc::new).collect();
        let roots: Vec<CrateRoot> = packages.iter().flat_map(|package| CrateRoot::among(tree, package)).collect();
        match roots.first() {
            Some(_) => Ok(Workspace { packages, roots }),
            None => Err(tree.empty()),
        }
    }
}
