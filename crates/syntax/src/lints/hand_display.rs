use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::{Lint, Reads};
use crate::model::{Impl, Name};
use crate::source::Source;

#[derive(Debug)]
struct Rendered {
    named: String,
    found: Found,
}

#[derive(Debug, Default)]
pub(crate) struct HandDisplay {
    rendered: Vec<Rendered>,
    parsed: Vec<String>,
}

impl HandDisplay {
    const RENDERER: &'static str = "Display";
    const PARSERS: [&'static str; 2] = ["Grammar", "FromStr"];
}

#[derive::hooked]
impl Hooks for HandDisplay {
    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let implemented = item.implemented().and_then(|path| path.names().next_back()).map(Name::text);
        let ty = item.ty().last().map(|segment| segment.name().text());
        match (implemented, ty) {
            (Some(renderer), Some(named)) if renderer == HandDisplay::RENDERER => {
                let found = Found::at(
                    item.line(),
                    format_args!("hand-written Display for {named}"),
                    "derive the output with serde through a port, or pair this renderer with its parser (Grammar \
                     or FromStr) in this file so the two can be held to a round trip",
                );
                self.rendered.push(Rendered { named, found });
                Descent::Into
            }
            (Some(parser), Some(named)) if HandDisplay::PARSERS.contains(&parser.as_str()) => {
                self.parsed.push(named);
                Descent::Into
            }
            (Some(_) | None, _) => Descent::Into,
        }
    }
}

impl<'file> Lint<'file> for HandDisplay {
    const HEADLINE: &'static str = "no hand-written Display except a renderer paired with its parser: output is serde-derived or a format that reads back";
    const READS: Reads = Reads::Every;

    type Fact = Findings;

    fn new(_source: &'file Source) -> HandDisplay {
        HandDisplay::default()
    }

    fn fact(self, source: &'file Source) -> Findings {
        let HandDisplay { rendered, parsed } = self;
        let unpaired = rendered.into_iter().filter(|shown| !parsed.contains(&shown.named));
        Findings::found(HandDisplay::HEADLINE, source.shown(), unpaired.map(|shown| shown.found).collect())
    }
}
