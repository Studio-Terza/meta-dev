use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Field, FnArg, GenericArgument, ItemEnum, ItemImpl, ItemStruct, ItemType, Macro, PathArguments, PathSegment,
    ReturnType, Signature, Type, TypePath, TypeTuple,
};

use crate::finding::Found;
use crate::gate::Gate;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::style;

#[derive(Debug, Default)]
pub(crate) struct TypeShape {
    found: Vec<Found>,
}

#[derive(Clone, Copy, Debug)]
struct Shape {
    problem: &'static str,
    fix: &'static str,
}

#[derive(Debug, Default)]
struct Shapes(Vec<Shape>);

impl Shape {
    const TUPLE: Shape =
        Shape { problem: "tuple in a signature or field", fix: "values that travel together are a struct" };
    const STRING_ERROR: Shape =
        Shape { problem: "Result with a String error", fix: "errors are an enum with thiserror" };
}

impl Shapes {
    fn of(root: &Type) -> Shapes {
        let mut shapes = Shapes::default();
        shapes.visit_type(root);
        shapes
    }
}

impl<'ast> Visit<'ast> for Shapes {
    fn visit_type_tuple(&mut self, tuple: &'ast TypeTuple) {
        self.0.extend(tuple.elems.first().map(|_| Shape::TUPLE));
        visit::visit_type_tuple(self, tuple);
    }

    fn visit_type_path(&mut self, path: &'ast TypePath) {
        let result = path.path.segments.last().filter(|segment| segment.ident == "Result");
        let error = result
            .and_then(|segment| match &segment.arguments {
                PathArguments::AngleBracketed(arguments) => arguments.args.iter().nth(1),
                PathArguments::None | PathArguments::Parenthesized(_) => None,
            })
            .and_then(|argument| match argument {
                GenericArgument::Type(error) => TypeShape::last_named(error, "String"),
                _ => None,
            });
        self.0.extend(error.map(|_string| Shape::STRING_ERROR));
        visit::visit_type_path(self, path);
    }
}

impl TypeShape {
    const BOOL_FIX: &'static str = "a stored flag is a stored mode, make it an enum or a type parameter";

    fn rooted<'ty>(&mut self, roots: impl Iterator<Item = &'ty Type>) -> Descent {
        let found = roots.flat_map(|root| {
            let line = root.span().start().line;
            Shapes::of(root).0.into_iter().map(move |shape| Found::at(line, shape.problem, shape.fix))
        });
        self.found.extend(found);
        Descent::Into
    }

    fn fielded<'field>(&mut self, fields: impl Iterator<Item = &'field Field>) -> Descent {
        let listed: Vec<&Field> = fields.collect();
        let flags = listed.iter().filter_map(|field| {
            let span = field.ident.as_ref().map_or_else(|| field.ty.span(), syn::Ident::span);
            TypeShape::last_named(&field.ty, "bool")
                .map(|_flag| Found::spanned(span, "bool field", TypeShape::BOOL_FIX))
        });
        self.found.extend(flags);
        self.rooted(listed.into_iter().map(|field| &field.ty))
    }

    fn last_named<'ty>(ty: &'ty Type, name: &str) -> Option<&'ty PathSegment> {
        match ty {
            Type::Path(TypePath { path, .. }) => path.segments.last().filter(|segment| segment.ident == name),
            _ => None,
        }
    }
}

impl Hooks for TypeShape {
    fn item_impl(&mut self, item: &ItemImpl) -> Descent {
        Descent::from(Gate::inherent(item).only(Gate::Entered))
    }

    fn macro_called(&mut self, _: &Macro) -> Expanded {
        Expanded::Statements
    }

    fn item_struct(&mut self, item: &ItemStruct) -> Descent {
        self.fielded(item.fields.iter())
    }

    fn item_enum(&mut self, item: &ItemEnum) -> Descent {
        self.fielded(item.variants.iter().flat_map(|variant| variant.fields.iter()))
    }

    fn item_type(&mut self, item: &ItemType) -> Descent {
        self.rooted([&*item.ty].into_iter())
    }

    fn signature(&mut self, signature: &Signature) -> Descent {
        let inputs = signature.inputs.iter().filter_map(|input| match input {
            FnArg::Typed(typed) => Some(&*typed.ty),
            FnArg::Receiver(_) => None,
        });
        let output = match &signature.output {
            ReturnType::Type(_, returned) => Some(&**returned),
            ReturnType::Default => None,
        };
        self.rooted(inputs.chain(output))
    }
}

style!(TypeShape, Ungated, "types carry their meaning: no bool fields, no tuples in signatures, no String errors");
