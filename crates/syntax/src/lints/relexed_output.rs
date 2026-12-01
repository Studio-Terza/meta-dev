use std::collections::BTreeSet;

use invariants::Ignoring;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{Attribute, Ident, ItemEnum, ItemImpl, ItemStruct, Meta, Path, Token, Type};

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Hooks};
use crate::ignored::Ignored;
use crate::lint::{Lint, Reads};
use crate::source::Source;

#[derive(Debug, Default)]
pub(crate) struct RelexedOutput {
    serialized: BTreeSet<String>,
    within: Option<Within>,
    lexed: Vec<Lexed>,
}

#[derive(Debug, Clone)]
struct Within {
    owner: String,
    implemented: Option<String>,
}

#[derive(Debug)]
struct Lexed {
    owner: String,
    line: usize,
}

impl RelexedOutput {
    const HEADLINE: &'static str =
        "our own output is never lexed back: a type we serialize is read by its derived Deserialize, never by a lexer";
    const FIX: &'static str =
        "make the type a table of typed fields and derive Deserialize; lex only what people and other programs write";
    const DERIVE: &'static str = "derive";
    const SERIALIZE: &'static str = "Serialize";
    const WHOLE: &'static str = "Whole";
    const LEXER: &'static str = "lexer";
    const READ: &'static str = "read";
    const GRAMMAR: &'static str = "Grammar";
    const CHECKED: &'static str = "Checked";

    fn serialized(ident: &Ident, attributes: &[Attribute]) -> Option<String> {
        let derives = attributes.iter().filter(|attribute| attribute.path().is_ident(RelexedOutput::DERIVE));
        let mut named = derives.filter_map(|derive| {
            derive.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated).ignoring(Ignored::Unparsed)
        });
        named
            .find_map(|metas| {
                metas
                    .into_iter()
                    .find(|meta| meta.path().segments.last().is_some_and(|last| last.ident == Self::SERIALIZE))
            })
            .map(|_derived| ident.to_string())
    }

    fn declared(&mut self, ident: &Ident, attributes: &[Attribute]) -> Descent {
        self.serialized.extend(RelexedOutput::serialized(ident, attributes));
        Descent::Into
    }

    fn lexing(within: &Within, path: &Path) -> Option<Lexed> {
        let named: Vec<String> = path.segments.iter().map(|segment| segment.ident.to_string()).collect();
        let called = named.last().map(String::as_str);
        let checking = within.implemented.as_deref() == Some(RelexedOutput::CHECKED);
        let whole = named.iter().map(String::as_str).find(|segment| *segment == RelexedOutput::WHOLE);
        let lexer = called.filter(|last| *last == RelexedOutput::LEXER);
        let read = called.filter(|last| checking && named.len() > 1 && *last == RelexedOutput::READ);
        whole.or(lexer).or(read).map(|_lexes| Lexed { owner: within.owner.clone(), line: path.span().start().line })
    }
}

impl Hooks for RelexedOutput {
    fn item_struct(&mut self, item: &ItemStruct) -> Descent {
        self.declared(&item.ident, &item.attrs)
    }

    fn item_enum(&mut self, item: &ItemEnum) -> Descent {
        self.declared(&item.ident, &item.attrs)
    }

    fn item_impl(&mut self, item: &ItemImpl) -> Descent {
        let named = match item.self_ty.as_ref() {
            Type::Path(typed) => typed.path.segments.last().map(|last| last.ident.to_string()),
            _ => None,
        };
        let implemented = item.trait_.as_ref().and_then(|(_, path, _)| path.segments.last());
        let within = named.map(|owner| Within { owner, implemented: implemented.map(|last| last.ident.to_string()) });
        let grammar = within.as_ref().filter(|each| each.implemented.as_deref() == Some(RelexedOutput::GRAMMAR));
        self.lexed.extend(grammar.map(|each| Lexed { owner: each.owner.clone(), line: item.span().start().line }));
        self.within = within;
        Descent::Into
    }

    fn left_item_impl(&mut self, _: &ItemImpl) {
        self.within = None;
    }

    fn path(&mut self, path: &Path) -> Descent {
        self.lexed.extend(self.within.as_ref().and_then(|within| RelexedOutput::lexing(within, path)));
        Descent::Into
    }
}

impl<'file> Lint<'file> for RelexedOutput {
    const HEADLINE: &'static str = RelexedOutput::HEADLINE;
    const READS: Reads = Reads::Every;

    type Fact = Findings;

    fn new(_: &'file Source) -> RelexedOutput {
        RelexedOutput::default()
    }

    fn fact(self, source: &'file Source) -> Findings {
        let RelexedOutput { serialized, lexed, .. } = self;
        let mut named = BTreeSet::new();
        let found = lexed
            .into_iter()
            .filter(|each| serialized.contains(&each.owner) && named.insert(each.owner.clone()))
            .map(|each| {
                Found::at(each.line, format_args!("{} is serialized and lexed back", each.owner), RelexedOutput::FIX)
            })
            .collect();
        Findings::found(RelexedOutput::HEADLINE, source.shown(), found)
    }
}
