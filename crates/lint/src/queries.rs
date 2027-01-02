use std::collections::BTreeSet;
use std::convert::Infallible;
use std::str::FromStr;

use file_ports::{Files, Text};
use grammar::{Spelt, Whole};
use json_derive::Foreign;
use logos::Logos;
use sqlite_ports::Described;
use syntax::File;

use crate::cache::{Cache, Drift};
use crate::failure::Failure;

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
    pub(crate) fn asked(files: &[File<'_>]) -> Queries {
        let asked = files.iter().flat_map(|file| {
            let Ok(Statements(written)) = file.parsed();
            written
        });
        Queries(asked.collect())
    }

    pub(crate) fn compared(&self, cache: &Cache<'_>, files: &impl Files) -> Result<Vec<Drift>, Failure> {
        let spelled: Vec<String> = self.0.iter().map(ToString::to_string).collect();
        let asked: Vec<&str> = spelled.iter().map(String::as_str).collect();
        if asked.is_empty() {
            Ok(Vec::new())
        } else {
            cache.drifted(files, &Described::all(&cache.schema(files)?.to_string(), &asked)?)
        }
    }
}
