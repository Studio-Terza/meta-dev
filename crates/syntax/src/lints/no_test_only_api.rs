use std::sync::Arc;

use proc_macro2::{TokenStream, TokenTree};
use syn::{Attribute, Field, ImplItem, Item, ItemImpl, ItemMod, Lit, Macro, Meta, Visibility};

use crate::finding::{Finding, Findings, Found};
use crate::gate::Gate;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Fact, Lint, Reads};
use crate::source::{Place, Source};
use crate::tokens::Tokens;
use crate::workspace::{Features, Listing, Package};

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct TestOnlyFacts(Findings);
}

#[derive(Debug)]
pub(crate) struct NoTestOnlyApi<'file> {
    source: &'file Source,
    found: Vec<Found>,
    gates: Vec<Gate>,
}

#[derive(Clone, Copy, Debug)]
enum Hidden {
    GatedOnTest,
    DocHidden,
}

impl Hidden {
    fn of(attributes: &[Attribute]) -> Option<Hidden> {
        let gated = Gate::of(attributes).only(Gate::Skipped).map(|_skipped| Hidden::GatedOnTest);
        gated.or_else(|| attributes.iter().find_map(Hidden::hiding))
    }

    fn hiding(attribute: &Attribute) -> Option<Hidden> {
        let list = match &attribute.meta {
            Meta::List(list) if list.path.is_ident("doc") => Some(list),
            Meta::List(_) | Meta::Path(_) | Meta::NameValue(_) => None,
        }?;
        let hidden =
            list.tokens.clone().into_iter().find(|tree| matches!(tree, TokenTree::Ident(ident) if ident == "hidden"));
        hidden.map(|_| Hidden::DocHidden)
    }

    fn found(self, visibility: &Visibility) -> Option<Found> {
        let (problem, fix) = match self {
            Hidden::GatedOnTest => {
                ("visible item gated on test", "remove the gate and test through the real public API")
            }
            Hidden::DocHidden => ("#[doc(hidden)] on a visible item", "document it as real API, or make it private"),
        };
        match visibility {
            Visibility::Public(token) => Some(Found::spanned(token.span, problem, fix)),
            Visibility::Restricted(restricted) => Some(Found::spanned(restricted.pub_token.span, problem, fix)),
            Visibility::Inherited => None,
        }
    }
}

impl NoTestOnlyApi<'_> {
    const TEST_WORDS: [&'static str; 5] = ["test", "tests", "testing", "mock", "mocks"];
    const CONDITIONS: [&'static str; 2] = ["cfg", "cfg_attr"];
    const FEATURE: &'static str = "feature";
    const FEATURE_FIX: &'static str = "remove the feature and test through the API every build has";

    fn testing(feature: &str) -> Option<String> {
        let letters: Vec<char> = feature.chars().collect();
        letters.chunk_by(|left, right| left.is_alphanumeric() == right.is_alphanumeric()).find_map(|word| {
            let spelled: String = word.iter().collect();
            NoTestOnlyApi::TEST_WORDS.contains(&spelled.as_str()).then_some(spelled)
        })
    }

    fn features(tokens: TokenStream) -> Vec<Found> {
        Tokens::streams(tokens)
            .into_iter()
            .flat_map(|stream| {
                let trees: Vec<TokenTree> = stream.into_iter().collect();
                let keyed =
                    trees.iter().zip(trees.iter().skip(2)).filter_map(|(key, value)| NoTestOnlyApi::keyed(key, value));
                keyed.collect::<Vec<Found>>()
            })
            .collect()
    }

    fn keyed(named: &TokenTree, valued: &TokenTree) -> Option<Found> {
        match (named, valued) {
            (TokenTree::Ident(key), TokenTree::Literal(value)) if key == NoTestOnlyApi::FEATURE => {
                match Lit::new(value.clone()) {
                    Lit::Str(feature) => {
                        let name = feature.value();
                        NoTestOnlyApi::testing(&name).map(|_word| {
                            Found::spanned(key.span(), format_args!("test feature {name}"), NoTestOnlyApi::FEATURE_FIX)
                        })
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn shown(&self) -> Option<&Source> {
        let open = self.gates.iter().all(|gate| *gate == Gate::Entered);
        Some(self.source).filter(|source| open && source.place() == Place::Shipped)
    }

    fn hidden(&mut self, attributes: &[Attribute], enclosing: Option<Hidden>, visibility: &Visibility) {
        let found = self
            .shown()
            .and_then(|_shown| Hidden::of(attributes).or(enclosing))
            .and_then(|hidden| hidden.found(visibility));
        self.found.extend(found);
    }
}

#[derive::hooked]
impl Hooks for NoTestOnlyApi<'_> {
    fn item(&mut self, item: &Item) -> Descent {
        let head = match item {
            Item::Const(constant) => Some((&constant.attrs, &constant.vis)),
            Item::Enum(enumeration) => Some((&enumeration.attrs, &enumeration.vis)),
            Item::Fn(function) => Some((&function.attrs, &function.vis)),
            Item::Mod(module) => Some((&module.attrs, &module.vis)),
            Item::Static(global) => Some((&global.attrs, &global.vis)),
            Item::Struct(structure) => Some((&structure.attrs, &structure.vis)),
            Item::Trait(trait_item) => Some((&trait_item.attrs, &trait_item.vis)),
            Item::Type(alias) => Some((&alias.attrs, &alias.vis)),
            Item::Union(union) => Some((&union.attrs, &union.vis)),
            Item::Use(import) => Some((&import.attrs, &import.vis)),
            _ => None,
        };
        head.map_or_default(|(attributes, visibility)| self.hidden(attributes, None, visibility));
        Descent::Into
    }

    fn item_mod(&mut self, module: &ItemMod) -> Descent {
        self.gates.push(Gate::of(&module.attrs));
        Descent::Into
    }

    fn left_item_mod(&mut self, _: &ItemMod) {
        self.gates.pop();
    }

    fn item_impl(&mut self, item: &ItemImpl) -> Descent {
        let enclosing = Hidden::of(&item.attrs);
        item.items.iter().for_each(|member| {
            let head = match member {
                ImplItem::Const(constant) => Some((&constant.attrs, &constant.vis)),
                ImplItem::Fn(function) => Some((&function.attrs, &function.vis)),
                ImplItem::Type(alias) => Some((&alias.attrs, &alias.vis)),
                _ => None,
            };
            head.map_or_default(|(attributes, visibility)| self.hidden(attributes, enclosing, visibility));
        });
        Descent::Into
    }

    fn field(&mut self, field: &Field) -> Descent {
        self.hidden(&field.attrs, None, &field.vis);
        Descent::Into
    }

    fn attribute(&mut self, attribute: &Attribute) -> Descent {
        let condition = NoTestOnlyApi::CONDITIONS.iter().any(|name| attribute.path().is_ident(name));
        let found = match (&attribute.meta, condition) {
            (Meta::List(list), true) => NoTestOnlyApi::features(list.tokens.clone()),
            _ => Vec::new(),
        };
        self.found.extend(found);
        Descent::Into
    }

    fn macro_called(&mut self, invocation: &Macro) -> Expanded {
        let condition = NoTestOnlyApi::CONDITIONS.iter().any(|name| invocation.path.is_ident(name));
        let found = if condition { NoTestOnlyApi::features(invocation.tokens.clone()) } else { Vec::new() };
        self.found.extend(found);
        Expanded::Nothing
    }
}

impl<'file> Lint<'file> for NoTestOnlyApi<'file> {
    const HEADLINE: &'static str = "shipped code has no test-only API";
    const READS: Reads = Reads::Every;

    type Fact = TestOnlyFacts;

    fn new(source: &'file Source) -> NoTestOnlyApi<'file> {
        NoTestOnlyApi { source, found: Vec::new(), gates: Vec::new() }
    }

    fn fact(self, source: &'file Source) -> TestOnlyFacts {
        TestOnlyFacts(Findings::found(NoTestOnlyApi::HEADLINE, source.shown(), self.found))
    }
}

impl Fact for TestOnlyFacts {
    fn findings(self, packages: &[Arc<Package>]) -> Vec<Finding> {
        let manifests = packages.iter().flat_map(|package| {
            Features::listed(package).iter().filter_map(|feature| {
                NoTestOnlyApi::testing(feature.name()).map(|_word| {
                    Found::at(
                        feature.line(),
                        format_args!("test feature {}", feature.name()),
                        NoTestOnlyApi::FEATURE_FIX,
                    )
                    .in_file(NoTestOnlyApi::HEADLINE, package.manifest())
                })
            })
        });
        self.0.into_iter().chain(manifests).collect()
    }
}
