use std::sync::Arc;

use pipeline::{Gathered, Measure};

use crate::finding::{Finding, Findings, Found};
use crate::gate::Gate;
use crate::hooks::{Descent, Expanded, reads};
use crate::lint::{Fact, Lint, Telling};
use crate::model::{Attribute, Attributes, Field, Head, Impl, Item, Macro, Module, Name, Stream, Token, Visibility};
use crate::source::{Place, Source};
use crate::workspace::{Features, Listing, Package};

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct TestOnlyFacts {
        found: Findings,
    }
}

#[derive(Debug)]
pub(crate) struct NoTestOnlyApi<'file> {
    source: &'file Source,
    found: Gathered<Found>,
    gates: Vec<Gate>,
}

#[derive(Clone, Copy, Debug)]
enum Hidden {
    GatedOnTest,
    DocHidden,
}

impl Hidden {
    fn of(attributes: Attributes<'_>) -> Option<Hidden> {
        let gated = attributes.gate().only(Gate::Skipped).map(|_skipped| Hidden::GatedOnTest);
        gated.or_else(|| attributes.named("doc").find_map(Hidden::hiding))
    }

    fn hiding(attribute: Attribute<'_>) -> Option<Hidden> {
        let hidden =
            attribute.listed()?.trees().into_iter().find(|tree| matches!(tree, Token::Word(word) if word == "hidden"));
        hidden.map(|_| Hidden::DocHidden)
    }

    fn found(self, visibility: Visibility) -> Option<Found> {
        let (problem, fix) = match self {
            Hidden::GatedOnTest => {
                ("visible item gated on test", "remove the gate and test through the real public API")
            }
            Hidden::DocHidden => ("#[doc(hidden)] on a visible item", "document it as real API, or make it private"),
        };
        match visibility {
            Visibility::Public(line) | Visibility::Restricted(line) => Some(Found::at(line, problem, fix)),
            Visibility::Private => None,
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

    fn features(tokens: Option<Stream>) -> Vec<Found> {
        let levels = tokens.map_or_default(|stream| stream.levels());
        levels
            .into_iter()
            .flat_map(|trees| {
                let keyed =
                    trees.iter().zip(trees.iter().skip(2)).filter_map(|(key, value)| NoTestOnlyApi::keyed(key, value));
                keyed.collect::<Vec<Found>>()
            })
            .collect()
    }

    fn keyed(named: &Token, valued: &Token) -> Option<Found> {
        match (named, valued) {
            (Token::Word(key), Token::Literal(value)) if *key == NoTestOnlyApi::FEATURE => {
                value.text().and_then(|name| {
                    NoTestOnlyApi::testing(&name).map(|_word| {
                        Found::at(key.line(), format_args!("test feature {name}"), NoTestOnlyApi::FEATURE_FIX)
                    })
                })
            }
            _ => None,
        }
    }

    fn shown(&self) -> Option<&Source> {
        let open = self.gates.iter().all(|gate| *gate == Gate::Entered);
        Some(self.source).filter(|source| open && source.place() == Place::Shipped)
    }

    fn hidden(&self, head: Head<'_>, enclosing: Option<Hidden>) -> Option<Found> {
        self.shown()
            .and_then(|_shown| Hidden::of(head.attributes).or(enclosing))
            .and_then(|hidden| hidden.found(head.visibility))
    }

    fn conditional(path: crate::model::Path<'_>) -> Option<Name<'_>> {
        path.single().filter(|name| NoTestOnlyApi::CONDITIONS.iter().any(|condition| name == condition))
    }
}

reads! {
    impl Hooks for NoTestOnlyApi<'_> {
        fn item(&mut self, item: Item<'_>) -> Descent {
            let found = item.head().and_then(|head| self.hidden(head, None));
            self.found.gathering(Vec::from_iter(found));
            Descent::Into
        }

        fn module(&mut self, module: Module<'_>) -> Descent {
            self.gates.joining(vec![module.attributes().gate()]);
            Descent::Into
        }

        fn left_module(&mut self, _: Module<'_>) {
            self.gates.pop();
        }

        fn implementation(&mut self, item: Impl<'_>) -> Descent {
            let enclosing = Hidden::of(item.attributes());
            let found: Vec<Found> = item.members().filter_map(|member| self.hidden(member, enclosing)).collect();
            self.found.gathering(found);
            Descent::Into
        }

        fn field(&mut self, field: Field<'_>) -> Descent {
            let head = Head { attributes: field.attributes(), visibility: field.visibility(), name: None };
            let found = self.hidden(head, None);
            self.found.gathering(Vec::from_iter(found));
            Descent::Into
        }

        fn attribute(&mut self, attribute: Attribute<'_>) -> Descent {
            let conditional = NoTestOnlyApi::conditional(attribute.path()).and(attribute.listed());
            self.found.gathering(NoTestOnlyApi::features(conditional));
            Descent::Into
        }

        fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
            let conditional = NoTestOnlyApi::conditional(invocation.path()).map(|_| invocation.tokens());
            self.found.gathering(NoTestOnlyApi::features(conditional));
            Expanded::Nothing
        }
    }
}

impl<'file> Lint<'file> for NoTestOnlyApi<'file> {
    const HEADLINE: &'static str = "shipped code has no test-only API";

    fn new(source: &'file Source) -> NoTestOnlyApi<'file> {
        NoTestOnlyApi { source, found: Gathered::default(), gates: Vec::new() }
    }
}

impl<'file> Telling<'file> for NoTestOnlyApi<'file> {
    type Fact = TestOnlyFacts;

    fn fact(self, source: &'file Source) -> TestOnlyFacts {
        TestOnlyFacts { found: Findings::found(NoTestOnlyApi::HEADLINE, source.shown(), self.found) }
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
        self.found.into_iter().chain(manifests).collect()
    }
}
