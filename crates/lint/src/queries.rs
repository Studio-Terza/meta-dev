use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::str::FromStr;

use file_ports::{FileFailure, Location, Text};
use grammar::Whole;
use json_derive::Foreign;
use logos::Logos;
use newtype::Newtype;
use newtype_derive::{Display, Newtype};
use sqlite_ports::Described;
use syntax::Reads;

use crate::cache::{Cache, Drift};

#[derive(Debug, Default)]
pub struct Queries {
    asked: BTreeSet<Sql>,
    kept: BTreeMap<Location, Text>,
}

#[derive(Newtype, Display, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Sql(String);

#[derive(Foreign, Debug)]
struct Statements(BTreeSet<Sql>);

#[derive(Logos, Debug)]
#[logos(skip "[^#]+")]
enum Written {
    #[regex(r##"#\[statement\([ \n]*"[^"\\]*""##, |plain| Whole::lexed(plain.slice()).and_then(Whole::only))]
    #[regex(r###"#\[statement\([ \n]*r#"([^"]|"[^#])*"#"###, |raw| Whole::lexed(raw.slice()).and_then(Whole::only))]
    Statement(Literal),
}

#[derive(Logos, Debug)]
#[logos(skip r"#\[statement\([ \n]*")]
enum Literal {
    #[regex(r#""[^"\\]*""#, |plain| plain.slice().get(1..plain.slice().len() - 1).map(|sql| Sql::new(sql.to_owned())))]
    #[regex(r##"r#"([^"]|"[^#])*"#"##, |raw| {
        raw.slice().get(3..raw.slice().len() - 2).map(|sql| Sql::new(sql.to_owned()))
    })]
    Quoted(Sql),
}

impl FromStr for Statements {
    type Err = Infallible;

    fn from_str(source: &str) -> Result<Statements, Infallible> {
        let written = Whole::known(source).into_iter().map(|Written::Statement(Literal::Quoted(sql))| sql);
        Ok(Statements(written.collect()))
    }
}

impl Queries {
    #[must_use]
    pub fn added(self, read: &BTreeMap<Location, Result<Text, FileFailure>>) -> Queries {
        let texts = read.iter().flat_map(|(path, held)| held.iter().map(move |text| (path, text)));
        let (sources, others): (Vec<_>, Vec<_>) = texts.partition(|(path, _)| Reads::source(path).is_some());
        let asked = sources.into_iter().flat_map(|(_, text)| text.parsed::<Statements>()).flat_map(|asked| asked.0);
        let kept = others.into_iter().map(|(path, text)| (path.normalized(), text.clone()));
        Queries {
            asked: self.asked.into_iter().chain(asked).collect(),
            kept: self.kept.into_iter().chain(kept).collect(),
        }
    }

    pub fn compared(&self, cache: &Cache) -> Vec<Drift> {
        let spelled: Vec<String> = self.asked.iter().map(ToString::to_string).collect();
        let asked: Vec<&str> = spelled.iter().map(String::as_str).collect();
        let described = self.kept.get(&cache.schema()).map(|schema| Described::all(&schema.to_string(), &asked));
        match described.map(|all| cache.drifted(&self.kept, &all?)) {
            Some(Ok(drifts)) => drifts,
            Some(Err(failure)) => vec![failure],
            None => Vec::new(),
        }
    }
}
