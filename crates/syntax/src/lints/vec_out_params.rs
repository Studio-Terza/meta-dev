use std::iter;

use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::style;
use crate::model::{Impl, Macro, Segment, Signature, Type};

#[derive(Debug, Default)]
pub(crate) struct VecOutParams {
    found: Gathered<Found>,
}

impl VecOutParams {
    const FIX: &'static str = "give the collection a type that owns its rules";

    fn vec_out(parameter: Type<'_>) -> Option<Segment<'_>> {
        let unwrapped =
            iter::successors(Some(parameter), |layer| layer.named("Option").and_then(|option| option.types().next()));
        unwrapped.last()?.mutable().and_then(|target| target.named("Vec"))
    }
}

impl Hooks for VecOutParams {
    const READS: Nodes = Nodes::of(&[Node::Impl, Node::Macro, Node::Signature]);

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        item.implemented().map_or(Descent::Into, |_trait| Descent::Over)
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }

    fn signature(&mut self, signature: Signature<'_>) -> Descent {
        let name = signature.name();
        let out = signature.parameters().filter(|parameter| VecOutParams::vec_out(parameter.ty()).is_some());
        let found: Vec<Found> = out
            .map(|parameter| Found::at(parameter.line(), format_args!("fn {}", name.text()), VecOutParams::FIX))
            .collect();
        self.found.gathering(found);
        Descent::Over
    }
}

style!(
    VecOutParams,
    "a &mut Vec parameter lets any caller push without the checks; give the collection a type that owns its rules"
);
