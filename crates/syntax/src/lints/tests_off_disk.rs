use std::collections::BTreeSet;
use std::path::Path as FilePath;
use std::sync::Arc;

use syn::spanned::Spanned;
use syn::{ItemUse, Macro, Path};

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Fact, Lint, Reads};
use crate::source::{Place, Source};
use crate::use_leaf::UseLeaf;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) enum DiskFact {
    Owns { crate_name: String },
    Touched { crate_name: String, spelled: String, path: Arc<FilePath>, line: usize },
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct DiskFacts(Vec<DiskFact>);
}

#[derive(Debug)]
pub(crate) struct TestsOffDisk {
    named: Vec<Named>,
}

#[derive(Debug)]
struct Named {
    spelled: String,
    line: usize,
}

impl Named {
    const STD: &'static str = "std";
    const FS: &'static str = "fs";
    const TEMPFILE: &'static str = "tempfile";

    fn disk(segments: &[String], line: usize) -> Option<Named> {
        let first = segments.first()?;
        let filed = first == Named::STD && segments.iter().any(|segment| segment == Named::FS);
        (filed || first == Named::TEMPFILE).then(|| Named { spelled: segments.join("::"), line })
    }
}

impl TestsOffDisk {
    const FIX: &'static str = "seed file-ports' Memory and hand it to the code under test; only a crate whose shipped code touches the disk tests the disk";
}

impl Hooks for TestsOffDisk {
    fn item_use(&mut self, item: &ItemUse) -> Descent {
        let leaves = UseLeaf::of_tree(&item.tree);
        let named = leaves.iter().filter_map(|leaf| {
            let ended = leaf.end().original;
            let segments: Vec<String> = leaf.path().iter().copied().chain(ended).map(ToString::to_string).collect();
            Named::disk(&segments, ended.map_or(item.use_token.span.start().line, |ident| ident.span().start().line))
        });
        self.named.extend(named.collect::<Vec<Named>>());
        Descent::Over
    }

    fn path(&mut self, path: &Path) -> Descent {
        let segments: Vec<String> = path.segments.iter().map(|segment| segment.ident.to_string()).collect();
        self.named.extend(Named::disk(&segments, path.span().start().line));
        Descent::Into
    }

    fn macro_called(&mut self, _: &Macro) -> Expanded {
        Expanded::Statements
    }
}

impl<'file> Lint<'file> for TestsOffDisk {
    const HEADLINE: &'static str = "a test reaches files through file-ports' Memory, never the real disk, outside a crate whose shipped code touches the disk";
    const READS: Reads = Reads::Every;

    type Fact = DiskFacts;

    fn new(_: &'file Source) -> TestsOffDisk {
        TestsOffDisk { named: Vec::new() }
    }

    fn fact(self, source: &'file Source) -> DiskFacts {
        let crate_name = source.package().crate_name();
        DiskFacts(match source.place() {
            Place::Shipped => self.named.first().map(|_named| DiskFact::Owns { crate_name }).into_iter().collect(),
            Place::Tests => self
                .named
                .into_iter()
                .map(|named| DiskFact::Touched {
                    crate_name: crate_name.clone(),
                    spelled: named.spelled,
                    path: Arc::clone(source.shown()),
                    line: named.line,
                })
                .collect(),
            Place::Elsewhere => Vec::new(),
        })
    }
}

impl Fact for DiskFacts {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        let facts = self.0;
        let owners: BTreeSet<&str> = facts
            .iter()
            .filter_map(|fact| match fact {
                DiskFact::Owns { crate_name } => Some(crate_name.as_str()),
                DiskFact::Touched { .. } => None,
            })
            .collect();
        facts
            .iter()
            .filter_map(|fact| match fact {
                DiskFact::Touched { crate_name, spelled, path, line } => {
                    (!owners.contains(crate_name.as_str())).then(|| {
                        Found::at(*line, format_args!("a test names {spelled}, the real disk"), TestsOffDisk::FIX)
                            .in_file(TestsOffDisk::HEADLINE, path)
                    })
                }
                DiskFact::Owns { .. } => None,
            })
            .collect()
    }
}
