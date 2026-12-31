use syn::visit::{self, Visit};
use syn::{FnArg, Generics, ImplItem, ItemEnum, ItemImpl, ItemStruct, ItemType, Macro, ReturnType, Signature, Type};

use crate::braces::Braces;
use crate::lints::{Lint, Search};
use crate::metadata::Charter;
use crate::typed::Typed;

#[derive(Debug)]
pub(crate) struct TypeShape;

impl Lint for TypeShape {
    const HEADLINE: &'static str = "types carry their meaning: no primitive leaves outside newtypes and ports, no bool fields, no tuples in signatures, no String errors";
}

impl TypeShape {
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
    const NEWTYPES: [&'static str; 5] = ["Column", "Deserialize", "Newtype", "Parsed", "Spelled"];
}

impl Search<'_, TypeShape> {
    fn shaped(&mut self, roots: &[&Type]) {
        let tuple = |ty: &&Type| matches!(ty, Type::Tuple(tuple) if !tuple.elems.is_empty());
        let textual = |ty: &&Type| {
            let error =
                Typed::last(ty).filter(|last| last.ident == "Result").and_then(|last| Typed::arguments(last).nth(1));
            error.and_then(Typed::last).is_some_and(|last| last.ident == "String")
        };
        self.note(
            roots.iter().copied().filter(|root| Typed::within(root).iter().any(tuple)),
            "a tuple; make it a struct",
        );
        self.note(
            roots.iter().copied().filter(|root| Typed::within(root).iter().any(textual)),
            "a String error; make it an enum",
        );
    }

    fn stored(&mut self, roots: &[&Type]) {
        let ported = self.file.charter() == Charter::Port;
        let leaf =
            |ty: &&Type| Typed::last(ty).is_some_and(|last| TypeShape::LEAVES.iter().any(|leaf| last.ident == leaf));
        let bare = roots.iter().copied().filter(|root| !ported && Typed::within(root).iter().any(leaf));
        self.note(bare, "a primitive leaf; wrap it in a newtype");
        self.shaped(roots);
    }

    fn fields(&mut self, fields: &[&Type]) {
        let flags = fields.iter().copied().filter(|ty| Typed::last(ty).is_some_and(|last| last.ident == "bool"));
        self.note(flags, "a bool field; a stored flag is a stored mode, make it an enum or a type parameter");
        self.stored(fields);
    }
}

impl<'ast> Visit<'ast> for Search<'_, TypeShape> {
    fn visit_item_struct(&mut self, item: &'ast ItemStruct) {
        let fields: Vec<&Type> = item.fields.iter().map(|field| &field.ty).collect();
        let newtype = Typed::derived(&item.attrs, &TypeShape::NEWTYPES);
        self.shaped(&fields);
        self.fields(newtype.map_or(&*fields, |_newtype| &[]));
        visit::visit_item_struct(self, item);
    }

    fn visit_item_enum(&mut self, item: &'ast ItemEnum) {
        let fields = item.variants.iter().flat_map(|variant| variant.fields.iter().map(|field| &field.ty));
        self.fields(&fields.collect::<Vec<&Type>>());
        visit::visit_item_enum(self, item);
    }

    fn visit_item_type(&mut self, alias: &'ast ItemType) {
        self.stored(&[&*alias.ty]);
    }

    fn visit_item_impl(&mut self, block: &'ast ItemImpl) {
        let worn = block.trait_.iter().flat_map(|(_, path, _)| &path.segments).flat_map(Typed::arguments);
        let associated = block.items.iter().filter_map(|item| match item {
            ImplItem::Type(associated) => Some(&associated.ty),
            _ => None,
        });
        self.stored(&worn.chain(associated).collect::<Vec<&Type>>());
        visit::visit_item_impl(self, block);
    }

    fn visit_generics(&mut self, generics: &'ast Generics) {
        self.stored(&Typed::bounds(generics));
    }

    fn visit_signature(&mut self, signature: &'ast Signature) {
        let taken = signature.inputs.iter().filter_map(|input| match input {
            FnArg::Typed(typed) => Some(&*typed.ty),
            FnArg::Receiver(_) => None,
        });
        let given = match &signature.output {
            ReturnType::Type(_, ty) => Some(&**ty),
            ReturnType::Default => None,
        };
        self.shaped(&taken.chain(given).collect::<Vec<&Type>>());
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        Braces::walk(invocation, self);
    }
}
