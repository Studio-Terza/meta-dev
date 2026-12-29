use pipeline::Measure;

use crate::finding::{Findings, Found};
use crate::gate::Gate;
use crate::head::{Head, Hidden};
use crate::hooks::{Descent, Expanded, Hooks, Node};
use crate::lint::{Lint, Telling};
use crate::model::{Attribute, Field, Impl, Item, Macro, Module, Name, Stream, Token};
use crate::source::{Place, Source};

#[derive(Debug)]
pub(crate) struct NoTestOnlyApi<'file> {
    source: &'file Source,
    found: Vec<Found>,
    gates: Vec<Gate>,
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
                value.text().and_then(|name| NoTestOnlyApi::feature(key.line(), &name))
            }
            _ => None,
        }
    }

    pub(crate) fn feature(line: usize, name: &str) -> Option<Found> {
        let word = NoTestOnlyApi::testing(name);
        word.map(|_word| Found::at(line, format_args!("test feature {name}"), NoTestOnlyApi::FEATURE_FIX))
    }

    fn shown(&self) -> Option<Place> {
        let open = self.gates.iter().all(|gate| *gate == Gate::Entered);
        Some(self.source.place()).filter(|place| open && *place == Place::Shipped)
    }

    fn conditional(path: crate::model::Path<'_>) -> Option<Name<'_>> {
        path.single().filter(|name| NoTestOnlyApi::CONDITIONS.iter().any(|condition| name == condition))
    }
}

impl Hooks for NoTestOnlyApi<'_> {
    const READS: &'static [Node] = &[Node::Item, Node::Module, Node::Impl, Node::Field, Node::Attribute];

    fn item(&mut self, item: Item<'_>) -> Descent {
        let found = self.shown().and(item.head()).and_then(|head| head.hidden(None));
        self.found.joining(Vec::from_iter(found));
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
        let shown = self.shown().into_iter().flat_map(|_place| item.members());
        self.found.joining(shown.filter_map(|member| member.hidden(enclosing)).collect());
        Descent::Into
    }

    fn field(&mut self, field: Field<'_>) -> Descent {
        let head = Head::new(field.attributes(), field.visibility());
        let found = self.shown().and_then(|_place| head.hidden(None));
        self.found.joining(Vec::from_iter(found));
        Descent::Into
    }

    fn attribute(&mut self, attribute: Attribute<'_>) -> Descent {
        let conditional = NoTestOnlyApi::conditional(attribute.path()).and(attribute.listed());
        self.found.joining(NoTestOnlyApi::features(conditional));
        Descent::Into
    }

    fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
        let conditional = NoTestOnlyApi::conditional(invocation.path()).map(|_| invocation.tokens());
        self.found.joining(NoTestOnlyApi::features(conditional));
        Expanded::Nothing
    }
}

impl<'file> Lint<'file> for NoTestOnlyApi<'file> {
    const HEADLINE: &'static str = "shipped code has no test-only API";

    fn new(source: &'file Source) -> NoTestOnlyApi<'file> {
        NoTestOnlyApi { source, found: Vec::new(), gates: Vec::new() }
    }
}

impl<'file> Telling<'file> for NoTestOnlyApi<'file> {
    type Fact = Findings;

    fn fact(self, source: &'file Source) -> Findings {
        source.findings(NoTestOnlyApi::HEADLINE, self.found)
    }
}
