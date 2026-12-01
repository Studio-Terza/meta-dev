use std::collections::BTreeSet;
use std::fmt;
use std::num::NonZeroU32;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use file_ports::Files;
use invariants::Ignoring;
use proc_macro2::Ident;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{ImplItem, Item, TraitItem, Type};
use toml_ports::Toml;

use crate::failure::Failure;
use crate::finding::Findings;
use crate::ignored::Ignored;
use crate::tree::Tree;

#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Smells {
    #[serde(default)]
    smell: Vec<Smell>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Smell {
    owner: String,
    words: String,
    path: PathBuf,
    item: Option<String>,
    fixed: Option<NonZeroU32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, strum::Display)]
#[strum(serialize_all = "lowercase")]
enum Half {
    Tune,
    Test,
}

#[derive(Debug)]
enum Standing {
    Fixed(NonZeroU32),
    Gone,
    Unplaced,
    Flagged(BTreeSet<&'static str>),
}

#[derive(Debug)]
pub(crate) struct Smelled {
    half: Half,
    smell: Smell,
    shown: Arc<Path>,
    standing: Standing,
}

#[derive(Debug)]
struct Named<'name> {
    name: &'name str,
    spans: Vec<RangeInclusive<usize>>,
}

impl Smells {
    const FILE: &'static str = "smells.toml";

    pub(crate) fn read(files: &impl Files, tree: &Tree) -> Result<Smells, Failure> {
        let path = tree.root().join(Smells::FILE);
        let text = files.read_text(&path).ignoring(Ignored::Unsmelled);
        let parsed = text.map(|read| Toml::read(read.as_ref()));
        parsed
            .unwrap_or_else(|| Ok(Smells::default()))
            .map_err(|source| Failure::Manifest { path: tree.shown(&path).to_path_buf(), source })
    }

    pub(crate) fn judged(self, tree: &Tree, findings: &Findings) -> Vec<Smelled> {
        let judged = |smell: Smell| {
            let real = tree.root().join(&smell.path);
            let shown = tree.shown(&real);
            let placed = smell.item.as_deref().map(|name| {
                let mut named = Named { name, spans: Vec::new() };
                let parsed = tree.text(&real).and_then(|text| syn::parse_file(text).ignoring(Ignored::Unparsed));
                parsed.map_or_default(|file| named.visit_file(&file));
                named.spans
            });
            let standing = match (smell.fixed, tree.below(&real).next(), placed) {
                (Some(pull), _, _) => Standing::Fixed(pull),
                (None, None, _) => Standing::Gone,
                (None, Some(_present), Some(items)) if items.is_empty() => Standing::Unplaced,
                (None, Some(_present), items) => Standing::Flagged(findings.flagging(&shown, items.as_deref())),
            };
            Smelled { half: Half::of(&smell.owner), smell, shown, standing }
        };
        let mut smelled: Vec<Smelled> = self.smell.into_iter().map(judged).collect();
        smelled.sort_by_key(|each| each.half);
        smelled
    }
}

impl Half {
    const TUNED_FIRST_DIGITS: u32 = 11;
    const HEX: u32 = 16;

    fn of(owner: &str) -> Half {
        let first = owner.chars().next().and_then(|digit| digit.to_digit(Half::HEX));
        match first {
            Some(digit) if digit < Half::TUNED_FIRST_DIGITS => Half::Tune,
            Some(_) | None => Half::Test,
        }
    }
}

impl Named<'_> {
    fn spanned(&mut self, ident: Option<&Ident>, whole: &impl Spanned) {
        let span = whole.span();
        let matched = ident.filter(|named| *named == self.name);
        self.spans.extend(matched.map(|_| span.start().line..=span.end().line));
    }

    fn last(written: &Type) -> Option<&Ident> {
        match written {
            Type::Path(path) => path.path.segments.last().map(|segment| &segment.ident),
            Type::Reference(reference) => Named::last(&reference.elem),
            _ => None,
        }
    }
}

impl<'ast> Visit<'ast> for Named<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        let ident = match item {
            Item::Const(named) => Some(&named.ident),
            Item::Enum(named) => Some(&named.ident),
            Item::Fn(named) => Some(&named.sig.ident),
            Item::Macro(named) => named.ident.as_ref(),
            Item::Mod(named) => Some(&named.ident),
            Item::Static(named) => Some(&named.ident),
            Item::Struct(named) => Some(&named.ident),
            Item::Trait(named) => Some(&named.ident),
            Item::Type(named) => Some(&named.ident),
            Item::Union(named) => Some(&named.ident),
            Item::Impl(block) => {
                let traited = block.trait_.as_ref().and_then(|(_, path, _)| path.segments.last());
                let ty = Named::last(&block.self_ty).filter(|ident| *ident == self.name);
                ty.or(traited.map(|segment| &segment.ident))
            }
            _ => None,
        };
        self.spanned(ident, item);
        visit::visit_item(self, item);
    }

    fn visit_impl_item(&mut self, member: &'ast ImplItem) {
        let ident = match member {
            ImplItem::Const(named) => Some(&named.ident),
            ImplItem::Fn(named) => Some(&named.sig.ident),
            ImplItem::Type(named) => Some(&named.ident),
            _ => None,
        };
        self.spanned(ident, member);
        visit::visit_impl_item(self, member);
    }

    fn visit_trait_item(&mut self, member: &'ast TraitItem) {
        let ident = match member {
            TraitItem::Const(named) => Some(&named.ident),
            TraitItem::Fn(named) => Some(&named.sig.ident),
            TraitItem::Type(named) => Some(&named.ident),
            _ => None,
        };
        self.spanned(ident, member);
        visit::visit_trait_item(self, member);
    }
}

impl fmt::Display for Smelled {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Smelled { half, smell, shown, standing } = self;
        let item = smell.item.as_deref().unwrap_or_default();
        write!(formatter, "smell {half} {} {item} (owner {}, {:?}): ", shown.display(), smell.owner, smell.words)?;
        match standing {
            Standing::Fixed(pull) => write!(formatter, "fixed by #{pull}"),
            Standing::Gone => formatter.write_str("no longer in the workspace"),
            Standing::Unplaced => formatter.write_str("no item of that name in the file"),
            Standing::Flagged(headlines) => match headlines.first() {
                Some(_) => {
                    write!(formatter, "flagged by {}", headlines.iter().copied().collect::<Vec<&str>>().join("; "))
                }
                None => formatter.write_str("no lint flags it"),
            },
        }
    }
}
