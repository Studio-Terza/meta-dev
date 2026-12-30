use std::iter;

use pipeline::Measure;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks, Node};
use crate::lint::style;
use crate::model::{Impl, Macro, Segment, Signature, Type};

#[derive(Debug, Default)]
pub(crate) struct VecOutParams {
    found: Vec<Found>,
}

impl VecOutParams {
    const FIX: &'static str = "give the collection a type that owns its rules";

    fn vec_out(parameter: Type<'_>) -> Option<Segment<'_>> {
        let unwrapped = iter::successors(Some(parameter), |layer| {
            layer.last().filter(|segment| segment.name() == "Option").and_then(|option| option.types().next())
        });
        let target = unwrapped.last()?.mutable().and_then(Type::last);
        target.filter(|segment| segment.name() == "Vec")
    }
}

impl Hooks for VecOutParams {
    const READS: &'static [Node] = &[Node::Impl, Node::Signature];

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        item.implemented().map_or(Descent::Into, |_trait| Descent::Over)
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }

    fn signature(&mut self, signature: Signature<'_>) -> Descent {
        let name = signature.name();
        let out = signature.parameters().filter(|parameter| VecOutParams::vec_out(parameter.ty()).is_some());
        let found: Vec<Found> =
            out.map(|parameter| Found::at(parameter.line(), format_args!("fn {name}"), VecOutParams::FIX)).collect();
        self.found.joining(found);
        Descent::Over
    }
}

style!(VecOutParams);
