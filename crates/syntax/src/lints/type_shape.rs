use pipeline::{Gathered, Measure};

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks, reads};
use crate::lint::{Lint, Telling};
use crate::model::{
    Alias, Attributes, Enum, Field, Generics, Impl, Macro, Parameter, Path, Segment, Signature, Struct, Tuple, Type,
    TypePath,
};
use crate::source::Source;
use crate::workspace::Charter;

#[derive(Debug)]
pub(crate) struct TypeShape {
    found: Gathered<Found>,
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

    fn of(leaves: Leaves, walk: impl FnOnce(&mut Shapes)) -> Shapes {
        let mut shapes = Shapes { leaves, found: Vec::new(), primitives: Vec::new() };
        walk(&mut shapes);
        shapes
    }
}

reads! {
    impl Hooks for Shapes {
        fn tuple(&mut self, tuple: Tuple<'_>) -> Descent {
            self.found.joining(Vec::from_iter((tuple.width() > 0).then_some(Shape::TUPLE)));
            Descent::Into
        }

        fn type_path(&mut self, path: TypePath<'_>) -> Descent {
            let last = path.path().last();
            let result = last.filter(|segment| segment.name() == "Result");
            let error = result.and_then(|segment| segment.types().nth(1)).and_then(|error| error.named("String"));
            self.found.joining(Vec::from_iter(error.map(|_string| Shape::STRING_ERROR)));
            let leaf = last.filter(|segment| Shapes::LEAVES.iter().any(|leaf| segment.name() == leaf));
            let position = match self.leaves {
                Leaves::Refused(position) => Some(position),
                Leaves::Wrapped => None,
            };
            self.primitives.joining(Vec::from_iter(leaf.and(position)));
            Descent::Into
        }
    }
}

impl TypeShape {
    const BOOL_FIX: &'static str = "a stored flag is a stored mode, make it an enum or a type parameter";
    const DERIVE: &'static str = "derive";
    const WRAPPERS: [&'static str; 2] = ["Newtype", "Spelled"];
    fn take(&mut self, line: usize, shapes: Shapes) {
        self.found.gathering(shapes.found.into_iter().map(|shape| Found::at(line, shape.problem, shape.fix)).collect());
        let checked = shapes.primitives.into_iter().filter(|position| *position != Position::TraitSignature);
        let refused = checked.filter(|_position| self.charter == Charter::Plain);
        let leaves = refused.map(|position| {
            let named: &'static str = position.into();
            Found::at(line, format_args!("primitive leaf in {named}"), Shapes::FIX)
        });
        self.found.gathering(leaves.collect());
    }

    fn rooted<'ty>(&mut self, roots: impl Iterator<Item = Type<'ty>>, leaves: Leaves) -> Descent {
        let _taken: usize =
            roots.map(|root| self.take(root.line(), Shapes::of(leaves, |shapes| shapes.walked(root)))).count();
        Descent::Into
    }

    fn fielded<'field>(&mut self, fields: impl Iterator<Item = Field<'field>>, leaves: Leaves) -> Descent {
        let listed: Vec<Field<'field>> = fields.collect();
        let flagged = match leaves {
            Leaves::Wrapped => Vec::new(),
            Leaves::Refused(_) => listed.clone(),
        };
        let flags = flagged.into_iter().filter_map(|field| {
            field.ty().named("bool").map(|_flag| Found::at(field.line(), "bool field", TypeShape::BOOL_FIX))
        });
        self.found.gathering(flags.collect());
        self.rooted(listed.into_iter().map(Field::ty), leaves)
    }

    fn generic(&mut self, generics: Generics<'_>) {
        self.take(generics.line(), Shapes::of(Leaves::Refused(Position::Bound), |shapes| shapes.walked(generics)));
    }

    fn wrapping(attributes: Attributes<'_>) -> Leaves {
        let derived = attributes.derives(TypeShape::DERIVE);
        let newtype = derived.iter().find(|derive| TypeShape::WRAPPERS.iter().any(|named| *derive == named));
        newtype.map_or(Leaves::Refused(Position::Field), |_newtype| Leaves::Wrapped)
    }
}

reads! {
    impl Hooks for TypeShape {
        fn implementation(&mut self, item: Impl<'_>) -> Descent {
            let arguments = item.implemented().into_iter().flat_map(Path::segments).flat_map(Segment::types);
            self.rooted(arguments, Leaves::Refused(Position::TypeArgument));
            self.rooted(item.associated(), Leaves::Refused(Position::Associated));
            self.generic(item.generics());
            let implementing = item.implemented().map_or(Implementing::Inherent, |_trait| Implementing::Trait);
            self.implementing.joining(vec![implementing]);
            Descent::Into
        }

        fn left_implementation(&mut self, _: Impl<'_>) {
            self.implementing.pop();
        }

        fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
            Expanded::Statements
        }

        fn structure(&mut self, item: Struct<'_>) -> Descent {
            self.generic(item.generics());
            self.fielded(item.fields(), TypeShape::wrapping(item.attributes()))
        }

        fn enumeration(&mut self, item: Enum<'_>) -> Descent {
            self.generic(item.generics());
            self.fielded(item.fields(), Leaves::Refused(Position::Field))
        }

        fn alias(&mut self, item: Alias<'_>) -> Descent {
            self.rooted([item.ty()].into_iter(), Leaves::Refused(Position::Alias))
        }

        fn signature(&mut self, signature: Signature<'_>) -> Descent {
            self.generic(signature.generics());
            let inputs = signature.parameters().map(Parameter::ty);
            let output = signature.output();
            let position = match self.implementing.last() {
                Some(Implementing::Trait) => Position::TraitSignature,
                Some(Implementing::Inherent) | None => Position::Signature,
            };
            self.rooted(inputs.chain(output), Leaves::Refused(position))
        }
    }
}

impl<'file> Lint<'file> for TypeShape {
    const HEADLINE: &'static str = "types carry their meaning: no primitive leaves outside newtypes and ports, no bool fields, no tuples in signatures, no String errors";

    fn new(source: &'file Source) -> TypeShape {
        TypeShape { found: Gathered::default(), implementing: Vec::new(), charter: source.package().charter() }
    }
}

impl<'file> Telling<'file> for TypeShape {
    type Fact = Findings;

    fn fact(self, source: &'file Source) -> Findings {
        Findings::found(TypeShape::HEADLINE, source.shown(), self.found)
    }
}
