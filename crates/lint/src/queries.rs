use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::str::FromStr;

use file_ports::{Files, Location, Text};
use grammar::{Spelt, Whole};
use json_derive::Foreign;
use logos::Logos;
use sqlite_ports::Described;

use crate::cache::{Cache, Drift};

#[derive(Debug)]
pub(crate) struct Queries(BTreeSet<Text>);

#[derive(Foreign, Debug)]
struct Statements(BTreeSet<Text>);

#[derive(Logos, Foreign, Debug)]
#[logos(skip "[^#]+")]
enum Written {
    #[regex(r##"#\[statement\([ \n]*"[^"\\]*""##, |plain| Whole::of(plain.slice()))]
    #[regex(r###"#\[statement\([ \n]*r#"([^"]|"[^#])*"#"###, |raw| Whole::of(raw.slice()))]
    Statement(Literal),
}

#[derive(Logos, Foreign, Debug)]
#[logos(skip r"#\[statement\([ \n]*")]
enum Literal {
    #[regex(r#""[^"\\]*""#, |plain| plain.slice().get(1..plain.slice().len() - 1).and_then(Text::spelled))]
    #[regex(r##"r#"([^"]|"[^#])*"#"##, |raw| raw.slice().get(3..raw.slice().len() - 2).and_then(Text::spelled))]
    Quoted(Text),
}

impl FromStr for Statements {
    type Err = Infallible;

    fn from_str(source: &str) -> Result<Statements, Infallible> {
        let written = Whole::known(source).into_iter().map(|Written::Statement(Literal::Quoted(sql))| sql);
        Ok(Statements(written.collect()))
    }
}

impl Queries {
    pub(crate) fn asked(sources: &BTreeMap<Location, Text>) -> Queries {
        Queries(sources.values().flat_map(|text| text.parsed::<Statements>()).flat_map(|asked| asked.0).collect())
    }

    pub(crate) fn compared(&self, cache: &Cache<'_>, files: &impl Files) -> Vec<Drift> {
        let spelled: Vec<String> = self.0.iter().map(ToString::to_string).collect();
        let asked: Vec<&str> = spelled.iter().map(String::as_str).collect();
        let described = cache.schema(files).map(|schema| Described::all(&schema.to_string(), &asked));
        match described.map(|all| cache.drifted(files, &all?)) {
            Some(Ok(drifts)) => drifts,
            Some(Err(failure)) => vec![failure],
            None => Vec::new(),
        }
    }
}
