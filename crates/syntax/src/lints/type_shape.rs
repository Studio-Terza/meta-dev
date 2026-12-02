use invariants::Ignoring;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Attribute, Field, FnArg, GenericArgument, Generics, ImplItem, ItemEnum, ItemImpl, ItemStruct, ItemType, Macro,
    Meta, PathArguments, PathSegment, ReturnType, Signature, Token, Type, TypePath, TypeTuple,
};

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::ignored::Ignored;
use crate::lint::{Lint, Reads};
use crate::source::Source;
use crate::workspace::Charter;

#[derive(Debug)]
pub(crate) struct TypeShape {
    found: Vec<Found>,
    implementing: Vec<Implementing>,
    charter: Charter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Implementing {
    Inherent,
    Trait,
}

#[derive(Clone, Copy, Debug)]
struct Shape {
    problem: &'static str,
    fix: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leaves {
    Refused(Position),
    Wrapped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr)]
#[strum(serialize_all = "kebab-case")]
enum Position {
    Field,
    Signature,
    TraitSignature,
    TypeArgument,
    Associated,
    Bound,
    Alias,
}

#[derive(Debug)]
struct Shapes {
    leaves: Leaves,
    found: Vec<Shape>,
    primitives: Vec<Position>,
}

impl Shape {
    const TUPLE: Shape =
        Shape { problem: "tuple in a signature or field", fix: "values that travel together are a struct" };
    const STRING_ERROR: Shape =
        Shape { problem: "Result with a String error", fix: "errors are an enum with thiserror" };
}

impl Shapes {
    const LEAVES: [&'static str; 24] = [
        "bool",
        "char",
        "str",
        "String",
        "u8",
        "u16",
        "u32",
        "u64",
        "u128",
        "usize",
        "i8",
        "i16",
        "i32",
        "i64",
        "i128",
        "isize",
        "f32",
        "f64",
        "Path",
        "PathBuf",
        "OsStr",
        "OsString",
        "NonZeroU32",
        "NonZeroU64",
    ];
    const FIX: &'static str = "wrap it in a newtype";

    fn of(root: &Type, leaves: Leaves) -> Shapes {
        let mut shapes = Shapes { leaves, found: Vec::new(), primitives: Vec::new() };
        shapes.visit_type(root);
        shapes
    }

    fn bounded(generics: &Generics) -> Shapes {
        let mut shapes = Shapes { leaves: Leaves::Refused(Position::Bound), found: Vec::new(), primitives: Vec::new() };
        shapes.visit_generics(generics);
        shapes
    }
}

impl<'ast> Visit<'ast> for Shapes {
    fn visit_type_tuple(&mut self, tuple: &'ast TypeTuple) {
        self.found.extend(tuple.elems.first().map(|_| Shape::TUPLE));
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
        self.found.extend(error.map(|_string| Shape::STRING_ERROR));
        let leaf = path.path.segments.last().filter(|segment| Shapes::LEAVES.iter().any(|leaf| segment.ident == leaf));
        let position = match self.leaves {
            Leaves::Refused(position) => Some(position),
            Leaves::Wrapped => None,
        };
        self.primitives.extend(leaf.and(position));
        visit::visit_type_path(self, path);
    }
}

impl TypeShape {
    const BOOL_FIX: &'static str = "a stored flag is a stored mode, make it an enum or a type parameter";
    const DERIVE: &'static str = "derive";
    const WRAPPERS: [&'static str; 2] = ["Newtype", "Spelled"];
    fn take(&mut self, line: usize, shapes: Shapes) {
        self.found.extend(shapes.found.into_iter().map(|shape| Found::at(line, shape.problem, shape.fix)));
        let checked = shapes.primitives.into_iter().filter(|position| *position != Position::TraitSignature);
        let refused = checked.filter(|_position| self.charter == Charter::Plain);
        self.found.extend(refused.map(|position| {
            let named: &'static str = position.into();
            Found::at(line, format_args!("primitive leaf in {named}"), Shapes::FIX)
        }));
    }

    fn rooted<'ty>(&mut self, roots: impl Iterator<Item = &'ty Type>, leaves: Leaves) -> Descent {
        roots.for_each(|root| self.take(root.span().start().line, Shapes::of(root, leaves)));
        Descent::Into
    }

    fn fielded<'field>(&mut self, fields: impl Iterator<Item = &'field Field>, leaves: Leaves) -> Descent {
        let listed: Vec<&Field> = fields.collect();
        let flagged = match leaves {
            Leaves::Wrapped => Vec::new(),
            Leaves::Refused(_) => listed.clone(),
        };
        let flags = flagged.into_iter().filter_map(|field| {
            let span = field.ident.as_ref().map_or_else(|| field.ty.span(), syn::Ident::span);
            TypeShape::last_named(&field.ty, "bool")
                .map(|_flag| Found::spanned(span, "bool field", TypeShape::BOOL_FIX))
        });
        self.found.extend(flags);
        self.rooted(listed.into_iter().map(|field| &field.ty), leaves)
    }

    fn generic(&mut self, generics: &Generics) {
        self.take(generics.span().start().line, Shapes::bounded(generics));
    }

    fn last_named<'ty>(ty: &'ty Type, name: &str) -> Option<&'ty PathSegment> {
        match ty {
            Type::Path(TypePath { path, .. }) => path.segments.last().filter(|segment| segment.ident == name),
            _ => None,
        }
    }

    fn wrapping(attributes: &[Attribute]) -> Leaves {
        let derives = attributes.iter().filter(|attribute| attribute.path().is_ident(TypeShape::DERIVE));
        let newtype = derives
            .filter_map(|derive| {
                derive.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated).ignoring(Ignored::Unparsed)
            })
            .flatten()
            .find(|meta| {
                meta.path()
                    .segments
                    .last()
                    .is_some_and(|last| TypeShape::WRAPPERS.iter().any(|named| last.ident == named))
            });
        newtype.map_or(Leaves::Refused(Position::Field), |_newtype| Leaves::Wrapped)
    }
}

#[derive::hooked]
impl Hooks for TypeShape {
    fn item_impl(&mut self, item: &ItemImpl) -> Descent {
        let arguments = item.trait_.iter().flat_map(|(_, path, _)| path.segments.iter()).flat_map(|segment| {
            match &segment.arguments {
                PathArguments::AngleBracketed(arguments) => arguments
                    .args
                    .iter()
                    .filter_map(|argument| match argument {
                        GenericArgument::Type(ty) => Some(ty),
                        _ => None,
                    })
                    .collect::<Vec<&Type>>(),
                PathArguments::None | PathArguments::Parenthesized(_) => Vec::new(),
            }
        });
        self.rooted(arguments, Leaves::Refused(Position::TypeArgument));
        let associated = item.items.iter().filter_map(|member| match member {
            ImplItem::Type(associated) => Some(&associated.ty),
            _ => None,
        });
        self.rooted(associated, Leaves::Refused(Position::Associated));
        self.generic(&item.generics);
        self.implementing.push(item.trait_.as_ref().map_or(Implementing::Inherent, |_trait| Implementing::Trait));
        Descent::Into
    }

    fn left_item_impl(&mut self, _: &ItemImpl) {
        self.implementing.pop();
    }

    fn macro_called(&mut self, _: &Macro) -> Expanded {
        Expanded::Statements
    }

    fn item_struct(&mut self, item: &ItemStruct) -> Descent {
        self.generic(&item.generics);
        self.fielded(item.fields.iter(), TypeShape::wrapping(&item.attrs))
    }

    fn item_enum(&mut self, item: &ItemEnum) -> Descent {
        self.generic(&item.generics);
        self.fielded(item.variants.iter().flat_map(|variant| variant.fields.iter()), Leaves::Refused(Position::Field))
    }

    fn item_type(&mut self, item: &ItemType) -> Descent {
        self.rooted([&*item.ty].into_iter(), Leaves::Refused(Position::Alias))
    }

    fn signature(&mut self, signature: &Signature) -> Descent {
        self.generic(&signature.generics);
        let inputs = signature.inputs.iter().filter_map(|input| match input {
            FnArg::Typed(typed) => Some(&*typed.ty),
            FnArg::Receiver(_) => None,
        });
        let output = match &signature.output {
            ReturnType::Type(_, returned) => Some(&**returned),
            ReturnType::Default => None,
        };
        let position = match self.implementing.last() {
            Some(Implementing::Trait) => Position::TraitSignature,
            Some(Implementing::Inherent) | None => Position::Signature,
        };
        self.rooted(inputs.chain(output), Leaves::Refused(position))
    }
}

impl<'file> Lint<'file> for TypeShape {
    const HEADLINE: &'static str = "types carry their meaning: no primitive leaves outside newtypes and ports, no bool fields, no tuples in signatures, no String errors";
    const READS: Reads = Reads::Ungated;

    type Fact = Findings;

    fn new(source: &'file Source) -> TypeShape {
        TypeShape { found: Vec::new(), implementing: Vec::new(), charter: source.package().charter() }
    }

    fn fact(self, source: &'file Source) -> Findings {
        Findings::found(TypeShape::HEADLINE, source.shown(), self.found)
    }
}
