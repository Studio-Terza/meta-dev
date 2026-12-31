use std::fmt;

use file_ports::{Line, Location};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Found {
    path: Location,
    line: Line,
    said: String,
}

impl Found {
    pub(crate) fn at(path: &Location, line: Line, said: impl fmt::Display) -> Found {
        Found { path: path.clone(), line, said: said.to_string() }
    }
}

impl fmt::Display for Found {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "{}:{}: {}", self.path.display(), self.line, self.said)
    }
}

macro_rules! lint {
    ($lint:ident, $headline:literal) => {
        #[derive(Debug)]
        pub(crate) struct $lint<'run> {
            file: &'run $crate::file::File<'run>,
            found: Vec<$crate::lint::Found>,
        }

        impl<'run> $lint<'run> {
            pub(crate) const HEADLINE: &'static str = $headline;

            pub(crate) fn found(file: &'run $crate::file::File<'run>) -> Vec<$crate::lint::Found> {
                let mut lint = $lint { file, found: Vec::new() };
                file.walk(&mut lint);
                lint.found
            }

            fn note<'node, Node: ::syn::spanned::Spanned + 'node>(
                &mut self,
                nodes: impl IntoIterator<Item = &'node Node>,
                said: impl ::std::fmt::Display,
            ) {
                let found = nodes.into_iter().map(|node| self.file.found(node, &said)).collect();
                ::pipeline::Measure::joining(&mut self.found, found);
            }
        }
    };
}

pub(crate) use lint;
