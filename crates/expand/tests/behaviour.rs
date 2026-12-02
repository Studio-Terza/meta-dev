use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc;
use std::thread;
use std::{fs, iter};

use console_ports::Inherited;
use expand::port::Real;
use expand::provenance::{Foreign, Ours};
use expand::store::Entry;
use expand::{Expansion, Input};
use proc_macro2::TokenStream;
use rusqlite::{Connection, Statement};
use serde::Serialize;
use sha2::{Digest, Sha256};
use syn::parse::{ParseStream, Parser};
use syn::visit::Visit;
use syn::{LitStr, Macro, Token, Type};
use test_failure::{Cases, Failed, Golden, Passed};

#[derive(Debug)]
struct Cache {
    root: PathBuf,
}

#[derive(Debug, Default)]
struct Queries(Vec<syn::Result<Vec<String>>>);

#[derive(Debug, Serialize)]
struct Written<'query> {
    query: &'query str,
    describe: Description,
}

#[derive(Debug, Serialize)]
struct Description {
    columns: Vec<Column>,
    parameters: Parameters,
    nullable: Vec<Option<bool>>,
}

#[derive(Debug, Serialize)]
struct Column {
    name: String,
    type_info: &'static str,
}

#[derive(Debug, Serialize)]
enum Parameters {
    Right(usize),
}

impl Cache {
    const ROOT: &'static str = "../..";
    const DIRECTORY: &'static str = ".sqlx";
    const CRATES: &'static str = "crates";
    const SCHEMA: &'static str = "crates/design-messages/src/schema.sql";
    const FIXTURES: &'static str = "fixtures";
    const RUST: &'static str = "rs";
    const RECORD: &'static str = "FIXTURE_RECORD";

    fn found() -> Cache {
        Cache { root: Path::new(env!("CARGO_MANIFEST_DIR")).join(Cache::ROOT) }
    }

    fn sources(directory: &Path) -> Result<Vec<PathBuf>, Failed> {
        let nested = fs::read_dir(directory)?
            .map(|entry| {
                let path = entry?.path();
                let fixture = path
                    .file_name()
                    .filter(|name| *name == Cache::FIXTURES || name.as_encoded_bytes().first() == Some(&b'.'));
                let rust =
                    path.extension().filter(|extension| *extension == Cache::RUST).map(|_rust| vec![path.clone()]);
                match (fixture, path.is_dir()) {
                    (Some(_fixture), _) => Ok(Vec::new()),
                    (None, true) => Cache::sources(&path),
                    (None, false) => Ok(rust.unwrap_or_default()),
                }
            })
            .collect::<Result<Vec<Vec<PathBuf>>, Failed>>()?;
        Ok(nested.into_iter().flatten().collect())
    }

    fn queries(&self) -> Result<Vec<String>, Failed> {
        let sources = Cache::sources(&self.root.join(Cache::CRATES))?;
        let (sender, receiver) = mpsc::channel();
        thread::scope(|scope| {
            let senders = iter::repeat_with(|| sender.clone());
            sources.iter().zip(senders).for_each(|(path, reporting)| {
                scope.spawn(move || reporting.send(Queries::of(path)));
            });
        });
        let read = receiver.try_iter().collect::<Result<Vec<Queries>, Failed>>()?;
        let found = read.into_iter().flat_map(|queries| queries.0).collect::<syn::Result<Vec<Vec<String>>>>()?;
        Ok(found.into_iter().flatten().collect())
    }

    fn regenerated(&self, queries: &[String]) -> Result<BTreeMap<String, String>, Failed> {
        let connection = Connection::open_in_memory()?;
        connection.execute_batch(&fs::read_to_string(self.root.join(Cache::SCHEMA))?)?;
        queries
            .iter()
            .map(|query| {
                let describe = Description::of(&connection.prepare(query)?)?;
                let text = serde_json::to_string_pretty(&Written { query, describe })?;
                Ok((format!("query-{}.json", hex::encode(Sha256::digest(query.as_bytes()))), format!("{text}\n")))
            })
            .collect()
    }

    fn held(&self) -> Result<BTreeMap<String, String>, Failed> {
        fs::read_dir(self.root.join(Cache::DIRECTORY))?
            .map(|entry| {
                let held = entry?;
                Ok((held.file_name().to_string_lossy().into_owned(), fs::read_to_string(held.path())?))
            })
            .collect()
    }

    fn rewritten(
        &self,
        wanted: &BTreeMap<String, String>,
        drifted: &BTreeSet<&String>,
    ) -> Result<Vec<PathBuf>, Failed> {
        drifted
            .iter()
            .map(|name| {
                let path = self.root.join(Cache::DIRECTORY).join(name);
                wanted.get(*name).map_or_else(|| fs::remove_file(&path), |text| fs::write(&path, text))?;
                Ok(path)
            })
            .collect()
    }
}

impl Description {
    fn of(statement: &Statement<'_>) -> Result<Description, Failed> {
        let described = (0..statement.column_count())
            .map(|at| {
                let name = statement.column_name(at)?.to_owned();
                let origin = statement.column_metadata(at)?;
                let declared = origin.and_then(|(_, _, _, declared, _, _, _, _)| declared);
                let type_info = declared.map_or("Null", |spelled| Column::stored(spelled.to_bytes()));
                Ok((Column { name, type_info }, origin.map(|(_, _, _, _, _, not_null, _, _)| !not_null)))
            })
            .collect::<Result<Vec<(Column, Option<bool>)>, Failed>>()?;
        let (columns, nullable) = described.into_iter().unzip();
        Ok(Description { columns, parameters: Parameters::Right(statement.parameter_count()), nullable })
    }
}

impl Column {
    fn stored(declared: &[u8]) -> &'static str {
        match declared.to_ascii_uppercase().as_slice() {
            b"INTEGER" | b"INT" => "Integer",
            b"REAL" => "Real",
            b"TEXT" => "Text",
            b"BLOB" => "Blob",
            _ => "Null",
        }
    }
}

impl Queries {
    const PORT: &'static str = "store_ports";
    const QUERY: &'static str = "query";

    fn of(path: &Path) -> Result<Queries, Failed> {
        let mut found = Queries::default();
        found.visit_file(&syn::parse_file(&fs::read_to_string(path)?)?);
        Ok(found)
    }

    fn literal(input: ParseStream<'_>) -> syn::Result<LitStr> {
        if !input.peek(LitStr) {
            input.parse::<Type>()?;
            input.parse::<Token![,]>()?;
        }
        let literal = input.parse::<LitStr>()?;
        input.parse::<TokenStream>()?;
        Ok(literal)
    }
}

impl<'ast> Visit<'ast> for Queries {
    fn visit_macro(&mut self, invocation: &'ast Macro) {
        let named = invocation.path.segments.iter().map(|segment| segment.ident.to_string()).collect::<Vec<String>>();
        let query = named
            .first()
            .filter(|port| *port == Queries::PORT)
            .and(named.last())
            .filter(|last| *last == Queries::QUERY);
        self.0.extend(
            query.map(|_query| Queries::literal.parse2(invocation.tokens.clone()).map(|literal| vec![literal.value()])),
        );
        syn::visit::visit_macro(self, invocation);
    }
}

#[test]
fn every_cached_query_is_what_the_schema_describes_and_no_other_is_cached() -> Result<ExitCode, Failed> {
    let cache = Cache::found();
    let queries = cache.queries()?;
    let wanted = cache.regenerated(&queries)?;
    let held = cache.held()?;
    let drifted: BTreeSet<&String> =
        wanted.keys().chain(held.keys()).filter(|name| wanted.get(*name) != held.get(*name)).collect();
    let unrecorded = Inherited.variable(OsStr::new(Cache::RECORD)).filter(|switch| *switch == "1").map_or_else(
        || Ok(drifted.clone()),
        |_record| cache.rewritten(&wanted, &drifted).map(|_rewritten| BTreeSet::new()),
    )?;
    assert_eq!(
        unrecorded,
        BTreeSet::new(),
        "the .sqlx cache drifted from the schema; rewrite it with FIXTURE_RECORD=1 cargo test -p expand"
    );
    Passed::all(queries.iter().map(|query| Passed::succeeded(Entry::<String>::found(query))))
}

const COLUMNS: &str = r#"{"describe": {"columns": [{"name": "a", "type_info": "Text"}, {"name": "b", "type_info": "Integer"}, {"name": "c", "type_info": "Null"}], "parameters": {"Right": 0}, "nullable": [true, false]}}"#;
const TWO_PARAMETERS: &str = r#"{"describe": {"columns": [], "parameters": {"Right": 2}, "nullable": []}}"#;

#[test]
fn a_cached_query_binds_only_what_it_takes_and_describes_its_columns() -> Result<ExitCode, Failed> {
    let entry: Entry<String> = serde_json::from_str(TWO_PARAMETERS)?;
    let refused = [1, 2, 3].map(|given| entry.bound(given).map_err(|refusal| refusal.to_string()));
    let unbound = |given: usize| Err(format!("the query takes 2 parameters but {given} are bound"));
    assert_eq!(refused, [unbound(1), Ok(2), unbound(3)]);
    let described: Entry<String> = serde_json::from_str(COLUMNS)?;
    let columns: Vec<String> = described
        .columns()
        .iter()
        .map(|column| {
            format!("{} {:?} {:?}", column.as_ref(), column.storage().spelled(), column.nullable().possible())
        })
        .collect();
    Passed::equal(
        columns.iter().map(String::as_str).collect::<Vec<&str>>().as_slice(),
        &["a Some(\"::std::string::String\") Some(Possible)", "b Some(\"i64\") None", "c None Some(Possible)"],
    )
}

#[derive(Debug, serde::Deserialize)]
struct Derived {
    ours: Vec<String>,
    foreign: Vec<String>,
    real: Vec<String>,
}

#[test]
fn every_derive_expands_its_items_as_the_golden_says() -> Result<ExitCode, Failed> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let derived: Derived = Cases::read(&manifest.join("tests/derived.toml"))?;
    let expanded = |kind: &str, item: &String, made: fn(TokenStream) -> TokenStream| -> Result<String, Failed> {
        Ok(format!("{kind} {item}\n  {}\n", made(item.parse::<TokenStream>()?)))
    };
    let shown = derived
        .ours
        .iter()
        .map(|item| expanded("ours", item, Input::<Ours>::derived))
        .chain(derived.foreign.iter().map(|item| expanded("foreign", item, Input::<Foreign>::derived)))
        .chain(derived.real.iter().map(|item| expanded("real", item, Input::<Real>::derived)))
        .collect::<Result<String, Failed>>()?;
    Golden::at(manifest, "tests/derived.txt").checked(&shown)
}
