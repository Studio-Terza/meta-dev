use std::marker::PhantomData;
use std::{iter, mem};

use invariants::Ignoring;
use pipeline::Measure;
use proc_macro2::{Ident, Literal as RawLiteral, TokenStream, TokenTree};
use quote::ToTokens;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Arm as RawArm, Attribute as RawAttribute, BinOp, Block as RawBlock, Expr as RawExpr, ExprAssign, ExprBinary,
    ExprCall, ExprForLoop, ExprIf, ExprLit, ExprLoop, ExprMatch, ExprMethodCall, ExprReference, ExprStruct, ExprWhile,
    Field as RawField, File as RawFile, FnArg, GenericArgument, GenericParam, Generics as RawGenerics, ImplItem,
    ImplItemConst, ImplItemFn, Item as RawItem, ItemConst, ItemEnum, ItemFn, ItemImpl, ItemMacro, ItemMod, ItemStruct,
    ItemTrait, ItemType, ItemUse, LifetimeParam, Lit, LitStr, Macro as RawMacro, Meta, MetaNameValue, Pat, PatOr,
    PatType, Path as RawPath, PathArguments, PathSegment, ReturnType, Signature as RawSignature, Stmt, Token,
    TraitBound, TraitItem, TraitItemFn, Type as RawType, TypeArray, TypePath as RawTypePath, TypeReference, TypeSlice,
    TypeTraitObject, TypeTuple, UseTree, VisRestricted, Visibility as RawVisibility, parse_str,
};

use crate::finding::Line;
use crate::gate::{Gate, TestMark};
use crate::ignored::Ignored;
use crate::known::Known;
use crate::named::Named;
use crate::tokens::Tokens;

macro_rules! views {
    ($life:lifetime; $($view:ident($node:ident: $syn:ty) { $($read:ident -> $returned:ty = $body:expr;)* })*) => {
        $(
            #[derive(Clone, Copy, Debug)]
            pub(crate) struct $view<$life>(&$life $syn);

            impl<$life> From<&$life $syn> for $view<$life> {
                fn from(node: &$life $syn) -> $view<$life> {
                    $view(node)
                }
            }

            impl<$life> $view<$life> {
                $(
                    pub(crate) fn $read(self) -> $returned {
                        let $node = self.0;
                        $body
                    }
                )*
            }
        )*
    };
}

views! {
    'node;

    File(file: RawFile) {
        items -> Items<'node> = Items(&file.items);
    }

    Items(items: [RawItem]) {
        iter -> impl Iterator<Item = Item<'node>> = items.iter().map(Item);
    }

    Item(item: RawItem) {
        head -> Option<Head<'node>> = Head::of(item);
        import -> Option<Use<'node>> = match item {
            RawItem::Use(used) => Some(Use(used)),
            _ => None,
        };
        module -> Option<Module<'node>> = match item {
            RawItem::Mod(module) => Some(Module(module)),
            _ => None,
        };
    }

    Module(module: ItemMod) {
        attributes -> Attributes<'node> = Attributes(&module.attrs);
        visibility -> Visibility = Visibility::of(&module.vis);
        name -> Name<'node> = Name(&module.ident);
        items -> Option<Items<'node>> = module.content.as_ref().map(|(_, items)| Items(items));
        lines -> usize = module.span().end().line - module.span().start().line + 1;
    }

    Use(item: ItemUse) {
        leaves -> Vec<UseLeaf<'node>> = UseLeaf::of_tree(&item.tree);
        visibility -> Visibility = Visibility::of(&item.vis);
        line -> Line = Line::from(item.use_token.span);
        rooting -> Rooting = Rooting::of(item.leading_colon);
    }

    Impl(item: ItemImpl) {
        attributes -> Attributes<'node> = Attributes(&item.attrs);
        implemented -> Option<Path<'node>> = item.trait_.as_ref().map(|(_, path, _)| Path(path));
        ty -> Type<'node> = Type(&item.self_ty);
        members -> impl Iterator<Item = Head<'node>> = item.items.iter().filter_map(Head::member);
        associated -> impl Iterator<Item = Type<'node>> = item.items.iter().filter_map(|member| match member {
            ImplItem::Type(associated) => Some(Type(&associated.ty)),
            _ => None,
        });
        line -> Line = Line::from(item.impl_token.span);
        generics -> Generics<'node> = Generics(&item.generics);
        colour -> Vec<Leaf<'node>> = item.trait_.as_ref().map_or_default(|(_, path, _)| {
            Pathing::of(|written| {
                written.spoken = Spoken::Trait;
                written.visit_path(path);
            })
            .found
        });
    }

    Trait(item: ItemTrait) {
        name -> Name<'node> = Name(&item.ident);
        header -> Header<'node> = Header { name: Name(&item.ident), generics: Generics(&item.generics) };
        actions -> usize = item
            .items
            .iter()
            .filter(|member| matches!(member, TraitItem::Fn(_) | TraitItem::Const(_)))
            .count();
    }

    Struct(item: ItemStruct) {
        attributes -> Attributes<'node> = Attributes(&item.attrs);
        name -> Name<'node> = Name(&item.ident);
        header -> Header<'node> = Header { name: Name(&item.ident), generics: Generics(&item.generics) };
        fields -> impl Iterator<Item = Field<'node>> = item.fields.iter().map(Field);
    }

    Enum(item: ItemEnum) {
        name -> Name<'node> = Name(&item.ident);
        header -> Header<'node> = Header { name: Name(&item.ident), generics: Generics(&item.generics) };
        fields -> impl Iterator<Item = Field<'node>> =
            item.variants.iter().flat_map(|variant| variant.fields.iter().map(Field));
    }

    Field(field: RawField) {
        attributes -> Attributes<'node> = Attributes(&field.attrs);
        visibility -> Visibility = Visibility::of(&field.vis);
        ty -> Type<'node> = Type(&field.ty);
        line -> Line = Line::from(field.ident.as_ref().map_or_else(|| field.ty.span(), Ident::span));
    }

    Alias(item: ItemType) {
        name -> Name<'node> = Name(&item.ident);
        header -> Header<'node> = Header { name: Name(&item.ident), generics: Generics(&item.generics) };
        ty -> Type<'node> = Type(&item.ty);
    }

    MacroItem(item: ItemMacro) {
        name -> Option<Name<'node>> = item.ident.as_ref().map(Name);
        invocation -> Macro<'node> = Macro(&item.mac);
    }

    Signature(signature: RawSignature) {
        name -> Name<'node> = Name(&signature.ident);
        generics -> Generics<'node> = Generics(&signature.generics);
        parameters -> impl Iterator<Item = Parameter<'node>> =
            signature.inputs.iter().filter_map(|input| match input {
                FnArg::Typed(typed) => Some(Parameter(typed)),
                FnArg::Receiver(_) => None,
            });
        receiver -> Receiver = Receiver::of(signature.inputs.first());
        output -> Option<Type<'node>> = match &signature.output {
            ReturnType::Type(_, returned) => Some(Type(returned)),
            ReturnType::Default => None,
        };
    }

    Parameter(parameter: PatType) {
        ty -> Type<'node> = Type(&parameter.ty);
        binding -> Option<Name<'node>> = match &*parameter.pat {
            Pat::Ident(bound) => Some(Name(&bound.ident)),
            _ => None,
        };
        line -> Line = Line::from(parameter.pat.span());
    }

    Generics(generics: RawGenerics) {
        line -> Line = Line::from(generics.span());
        names -> Vec<Named> = generics
            .params
            .iter()
            .filter_map(|parameter| match parameter {
                GenericParam::Type(taken) => Some(Named::from(&taken.ident)),
                GenericParam::Const(taken) => Some(Named::from(&taken.ident)),
                GenericParam::Lifetime(_) => None,
            })
            .collect();
        leaves -> Vec<Leaf<'node>> = Pathing::of(|written| written.visit_generics(generics)).found;
    }

    Block(block: RawBlock) {
        statements -> impl ExactSizeIterator<Item = Statement<'node>> = block.stmts.iter().map(Statement);
    }

    Statement(statement: Stmt) {
        expr -> Option<Expr<'node>> = match statement {
            Stmt::Expr(expr, _) => Some(Expr(expr)),
            Stmt::Local(_) | Stmt::Item(_) | Stmt::Macro(_) => None,
        };
        ending -> Ending = match statement {
            Stmt::Expr(_, None) => Ending::Open,
            Stmt::Expr(_, Some(_)) | Stmt::Local(_) | Stmt::Item(_) | Stmt::Macro(_) => {
                Ending::Closed
            }
        };
        line -> Line = Line::from(statement.span());
    }

    Expr(expr: RawExpr) {
        kind -> ExprKind<'node> = ExprKind::of(expr);
        line -> Line = Line::from(expr.span());
    }

    Call(call: ExprCall) {
        func -> Expr<'node> = Expr(&call.func);
        args -> impl ExactSizeIterator<Item = Expr<'node>> = call.args.iter().map(Expr);
    }

    MethodCall(call: ExprMethodCall) {
        method -> Name<'node> = Name(&call.method);
        args -> impl ExactSizeIterator<Item = Expr<'node>> = call.args.iter().map(Expr);
    }

    Literal(literal: ExprLit) {
        kind -> LiteralKind = match &literal.lit {
            Lit::Str(text) => LiteralKind::Text(Text::of(text)),
            Lit::Int(integer) => LiteralKind::Integer(integer.base10_digits().to_owned()),
            Lit::Bool(_) => LiteralKind::Flag,
            _ => LiteralKind::Other,
        };
    }

    Reference(reference: ExprReference) {
        expr -> Expr<'node> = Expr(&reference.expr);
    }

    Elements(elements: Punctuated<RawExpr, Token![,]>) {
        iter -> impl ExactSizeIterator<Item = Expr<'node>> = elements.iter().map(Expr);
    }

    Built(built: ExprStruct) {
        values -> impl Iterator<Item = Expr<'node>> = built.fields.iter().map(|field| Expr(&field.expr));
    }

    Match(matched: ExprMatch) {
        arms -> impl Iterator<Item = Arm<'node>> = matched.arms.iter().map(Arm);
    }

    Arm(arm: RawArm) {
        pattern -> Pattern<'node> = Pattern(&arm.pat);
        body -> Expr<'node> = Expr(&arm.body);
        guard -> Option<Expr<'node>> = arm.guard.as_ref().map(|(_, guard)| Expr(guard));
    }

    If(branch: ExprIf) {
        line -> Line = Line::from(branch.if_token.span);
        otherwise -> Option<Expr<'node>> = branch.else_branch.as_ref().map(|(_, otherwise)| Expr(otherwise));
    }

    Assign(assign: ExprAssign) {
        target -> Expr<'node> = Expr(&assign.left);
        line -> Line = Line::from(assign.eq_token.span);
    }

    Binary(binary: ExprBinary) {
        target -> Expr<'node> = Expr(&binary.left);
        compound -> Option<Line> = Some(binary.op)
            .filter(|op| {
                matches!(
                    op,
                    BinOp::AddAssign(_)
                        | BinOp::SubAssign(_)
                        | BinOp::MulAssign(_)
                        | BinOp::DivAssign(_)
                        | BinOp::RemAssign(_)
                        | BinOp::BitXorAssign(_)
                        | BinOp::BitAndAssign(_)
                        | BinOp::BitOrAssign(_)
                        | BinOp::ShlAssign(_)
                        | BinOp::ShrAssign(_)
                )
            })
            .map(|op| Line::from(op.span()));
    }

    Pattern(pattern: Pat) {
        kind -> PatternKind<'node> = match pattern {
            Pat::Path(path) => PatternKind::Path(Path(&path.path)),
            Pat::Or(alternatives) => PatternKind::Or(Alternatives(alternatives)),
            _ => PatternKind::Other,
        };
    }

    Alternatives(alternatives: PatOr) {
        iter -> impl Iterator<Item = Pattern<'node>> = alternatives.cases.iter().map(Pattern);
    }

    Lifetime(parameter: LifetimeParam) {
        name -> Name<'node> = Name(&parameter.lifetime.ident);
    }

    TraitObject(object: TypeTraitObject) {
        line -> Option<Line> = object.dyn_token.map(|keyword| Line::from(keyword.span));
    }

    TypePath(written: RawTypePath) {
        path -> Path<'node> = Path(&written.path);
    }

    Type(ty: RawType) {
        bare -> Type<'node> = Type(Tokens::bare(ty));
        path -> Option<Path<'node>> = match ty {
            RawType::Path(written) if written.qself.is_none() => Some(Path(&written.path)),
            _ => None,
        };
        line -> Line = Line::from(ty.span());
        tokens -> Stream = Stream(ty.to_token_stream());
    }

    Path(path: RawPath) {
        names -> impl DoubleEndedIterator<Item = Name<'node>> + ExactSizeIterator =
            path.segments.iter().map(|segment| Name(&segment.ident));
        segments -> impl Iterator<Item = Segment<'node>> = path.segments.iter().map(Segment);
        last -> Option<Segment<'node>> = path.segments.last().map(Segment);
        single -> Option<Name<'node>> = path.get_ident().map(Name);
        spelled -> Vec<Named> = path.segments.iter().map(|segment| Named::from(&segment.ident)).collect();
        line -> Line = Line::from(path.span());
        rooting -> Rooting = Rooting::of(path.leading_colon);
    }

    Segment(segment: PathSegment) {
        name -> Name<'node> = Name(&segment.ident);
        types -> impl Iterator<Item = Type<'node>> = {
            let angled = match &segment.arguments {
                PathArguments::AngleBracketed(angled) => Some(angled.args.iter()),
                PathArguments::None | PathArguments::Parenthesized(_) => None,
            };
            angled.into_iter().flatten().filter_map(|argument| match argument {
                GenericArgument::Type(written) => Some(Type(written)),
                _ => None,
            })
        };
    }

    Attributes(attributes: [RawAttribute]) {
        gate -> Gate = Gate::of(attributes);
        test_mark -> Option<TestMark> = TestMark::among(attributes).map(|_marked| TestMark);
        iter -> impl Iterator<Item = Attribute<'node>> = attributes.iter().map(Attribute);
    }

    Attribute(attribute: RawAttribute) {
        known -> Option<Known> = Known::of(attribute.path());
        listed -> Option<Stream> = match &attribute.meta {
            Meta::List(list) => Some(Stream(list.tokens.clone())),
            Meta::Path(_) | Meta::NameValue(_) => None,
        };
        names -> Vec<Word> = attribute
            .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
            .ignoring(Ignored::Unparsed)
            .map_or_default(|metas| {
                metas.iter().filter_map(|meta| meta.path().segments.last()).map(|last| Word(last.ident.clone())).collect()
            });
        line -> Line = Line::from(attribute.span());
    }

    Macro(invocation: RawMacro) {
        path -> Path<'node> = Path(&invocation.path);
        tokens -> Stream = Stream(invocation.tokens.clone());
        line -> Line = Line::from(invocation.bang_token.span);
        invoked -> Invoked = Invoked::of(invocation);
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ExprKind<'node> {
    Path(Path<'node>),
    Call(Call<'node>),
    MethodCall(MethodCall<'node>),
    Lit(Literal<'node>),
    Paren(Expr<'node>),
    Reference(Reference<'node>),
    Field(Expr<'node>),
    Index(Expr<'node>),
    Tuple(Elements<'node>),
    Array(Elements<'node>),
    Struct(Built<'node>),
    Match(Match<'node>),
    If,
    Other,
}

#[derive(Clone, Debug)]
pub(crate) enum LiteralKind {
    Text(Text),
    Integer(String),
    Flag,
    Other,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PatternKind<'node> {
    Path(Path<'node>),
    Or(Alternatives<'node>),
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Visibility {
    Public(Line),
    Restricted(Line),
    Private,
}

#[derive(strum::IntoStaticStr, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[strum(serialize_all = "kebab-case")]
pub(crate) enum Receiver {
    Consumed,
    Observed,
    Transitioned,
    Detached,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    Free,
    Member,
    Declared,
}

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
pub(crate) enum Looping {
    Loop,
    #[strum(serialize = "for loop")]
    For,
    #[strum(serialize = "while loop")]
    While,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mutability {
    Mutable,
    Shared,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Spoken {
    #[default]
    Type,
    Trait,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Header<'node> {
    pub name: Name<'node>,
    pub generics: Generics<'node>,
}

#[derive(Clone, Debug)]
pub(crate) struct Leaf<'node> {
    pub borrows: Vec<Mutability>,
    pub at: Vec<usize>,
    pub made: Constructor<'node>,
    pub spoken: Spoken,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Constructor<'node> {
    Named(Path<'node>),
    Builtin(Builtin),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Builtin {
    Unit,
    Tuple,
    Slice,
    Array,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ending {
    Closed,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rooting {
    Global,
    Relative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Invoked {
    Defining,
    Calling,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    Exported,
    Internal,
}

pub(crate) trait Walkable {
    fn walked_by<Visitor: for<'ast> Visit<'ast>>(self, visitor: &mut Visitor);
}

#[derive(Debug)]
struct Under<'tree> {
    path: Vec<Name<'tree>>,
    tree: &'tree UseTree,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct UseEnd<'tree> {
    pub original: Option<Name<'tree>>,
    pub bound: Option<Name<'tree>>,
}

#[derive(Debug)]
pub(crate) struct UseLeaf<'tree> {
    pub path: Vec<Name<'tree>>,
    pub end: UseEnd<'tree>,
    pub taken: Taken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Taken {
    Named,
    Whole,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Name<'node>(&'node Ident);

#[derive(Clone, Debug)]
pub(crate) struct Word(Ident);

#[derive(Clone, Debug)]
pub(crate) struct Text {
    pub value: String,
    pub line: Line,
}

#[derive(Clone, Debug)]
pub(crate) struct Spelling {
    pub names: Vec<Named>,
    pub rooting: Rooting,
    pub line: Line,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Head<'node> {
    pub attributes: Attributes<'node>,
    pub visibility: Visibility,
    pub name: Option<Name<'node>>,
}

#[derive(Clone, Debug)]
pub(crate) struct Stream(TokenStream);

#[derive(Clone, Debug)]
pub(crate) enum Token {
    Word(Word),
    Mark(char),
    Literal(Lexeme),
    Group,
}

#[derive(Clone, Debug)]
pub(crate) struct Lexeme(RawLiteral);

#[derive(Clone, Copy, Debug)]
enum Defined<'node> {
    Free(&'node ItemFn),
    Member(&'node ImplItemFn),
    Declared(&'node TraitItemFn),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Function<'node>(Defined<'node>);

#[derive(Clone, Copy, Debug)]
enum Valued<'node> {
    Item(&'node ItemConst),
    Member(&'node ImplItemConst),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Constant<'node>(Valued<'node>);

#[derive(Clone, Copy, Debug)]
enum Looped<'node> {
    Loop(&'node ExprLoop),
    For(&'node ExprForLoop),
    While(&'node ExprWhile),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Loop<'node>(Looped<'node>);

#[derive(Clone, Copy, Debug)]
pub(crate) struct Restricted<'node>(PhantomData<&'node VisRestricted>);

impl<'node> ExprKind<'node> {
    fn of(expr: &'node RawExpr) -> ExprKind<'node> {
        match expr {
            RawExpr::Path(path) => ExprKind::Path(Path(&path.path)),
            RawExpr::Call(call) => ExprKind::Call(Call(call)),
            RawExpr::MethodCall(call) => ExprKind::MethodCall(MethodCall(call)),
            RawExpr::Lit(literal) => ExprKind::Lit(Literal(literal)),
            RawExpr::Paren(paren) => ExprKind::Paren(Expr(&paren.expr)),
            RawExpr::Reference(reference) => ExprKind::Reference(Reference(reference)),
            RawExpr::Field(field) => ExprKind::Field(Expr(&field.base)),
            RawExpr::Index(index) => ExprKind::Index(Expr(&index.expr)),
            RawExpr::Tuple(tuple) => ExprKind::Tuple(Elements(&tuple.elems)),
            RawExpr::Array(array) => ExprKind::Array(Elements(&array.elems)),
            RawExpr::Struct(built) => ExprKind::Struct(Built(built)),
            RawExpr::Match(matched) => ExprKind::Match(Match(matched)),
            RawExpr::If(_branch) => ExprKind::If,
            _ => ExprKind::Other,
        }
    }
}

impl<'node> Head<'node> {
    fn of(item: &'node RawItem) -> Option<Head<'node>> {
        let head = match item {
            RawItem::Const(constant) => Some((&constant.attrs, &constant.vis, Some(&constant.ident))),
            RawItem::Enum(declared) => Some((&declared.attrs, &declared.vis, Some(&declared.ident))),
            RawItem::Fn(function) => Some((&function.attrs, &function.vis, Some(&function.sig.ident))),
            RawItem::Mod(module) => Some((&module.attrs, &module.vis, Some(&module.ident))),
            RawItem::Static(declared) => Some((&declared.attrs, &declared.vis, Some(&declared.ident))),
            RawItem::Struct(declared) => Some((&declared.attrs, &declared.vis, Some(&declared.ident))),
            RawItem::Trait(declared) => Some((&declared.attrs, &declared.vis, Some(&declared.ident))),
            RawItem::TraitAlias(declared) => Some((&declared.attrs, &declared.vis, Some(&declared.ident))),
            RawItem::Type(declared) => Some((&declared.attrs, &declared.vis, Some(&declared.ident))),
            RawItem::Union(declared) => Some((&declared.attrs, &declared.vis, Some(&declared.ident))),
            RawItem::Use(import) => Some((&import.attrs, &import.vis, None)),
            _ => None,
        };
        head.map(|(attributes, visibility, name)| Head {
            attributes: Attributes(attributes),
            visibility: Visibility::of(visibility),
            name: name.map(Name),
        })
    }

    fn member(member: &'node ImplItem) -> Option<Head<'node>> {
        let head = match member {
            ImplItem::Const(constant) => Some((&constant.attrs, &constant.vis, &constant.ident)),
            ImplItem::Fn(function) => Some((&function.attrs, &function.vis, &function.sig.ident)),
            ImplItem::Type(alias) => Some((&alias.attrs, &alias.vis, &alias.ident)),
            _ => None,
        };
        head.map(|(attributes, visibility, name)| Head {
            attributes: Attributes(attributes),
            visibility: Visibility::of(visibility),
            name: Some(Name(name)),
        })
    }
}

impl Visibility {
    pub(crate) fn of(visibility: &RawVisibility) -> Visibility {
        match visibility {
            RawVisibility::Public(token) => Visibility::Public(Line::from(token.span)),
            RawVisibility::Restricted(restricted) => Visibility::Restricted(Line::from(restricted.pub_token.span)),
            RawVisibility::Inherited => Visibility::Private,
        }
    }

    pub(crate) fn reach(self) -> Reach {
        match self {
            Visibility::Public(_) => Reach::Exported,
            Visibility::Restricted(_) | Visibility::Private => Reach::Internal,
        }
    }
}

impl Receiver {
    fn of(argument: Option<&FnArg>) -> Receiver {
        match argument {
            Some(FnArg::Receiver(receiver)) => match (&receiver.reference, &receiver.mutability) {
                (None, _) => Receiver::Consumed,
                (Some(_), None) => Receiver::Observed,
                (Some(_), Some(_)) => Receiver::Transitioned,
            },
            Some(FnArg::Typed(_)) | None => Receiver::Detached,
        }
    }
}

#[derive(Debug, Default)]
struct Pathing<'node> {
    spoken: Spoken,
    borrows: Vec<Mutability>,
    above: Vec<usize>,
    beside: usize,
    found: Vec<Leaf<'node>>,
}

impl<'node> Pathing<'node> {
    fn of(walk: impl FnOnce(&mut Pathing<'node>)) -> Pathing<'node> {
        let mut written = Pathing::default();
        walk(&mut written);
        written
    }

    fn entered(&mut self, made: Constructor<'node>, within: impl FnOnce(&mut Pathing<'node>)) {
        let spoken = mem::take(&mut self.spoken);
        let borrows = mem::take(&mut self.borrows);
        let beside = mem::take(&mut self.beside);
        self.above.joining(vec![beside]);
        self.found.joining(vec![Leaf { borrows, at: self.above.clone(), made, spoken }]);
        within(self);
        self.above.pop();
        self.beside = beside + 1;
    }
}

impl<'node> Visit<'node> for Pathing<'node> {
    fn visit_type_reference(&mut self, borrowed: &'node TypeReference) {
        self.borrows.joining(vec![Mutability::of(borrowed.mutability)]);
        visit::visit_type_reference(self, borrowed);
        self.borrows = Vec::new();
    }

    fn visit_path(&mut self, written: &'node RawPath) {
        self.entered(Constructor::Named(Path(written)), |within| visit::visit_path(within, written));
    }

    fn visit_type_tuple(&mut self, written: &'node TypeTuple) {
        let built = if written.elems.is_empty() { Builtin::Unit } else { Builtin::Tuple };
        self.entered(Constructor::Builtin(built), |within| visit::visit_type_tuple(within, written));
    }

    fn visit_type_slice(&mut self, written: &'node TypeSlice) {
        self.entered(Constructor::Builtin(Builtin::Slice), |within| visit::visit_type_slice(within, written));
    }

    fn visit_type_array(&mut self, written: &'node TypeArray) {
        self.entered(Constructor::Builtin(Builtin::Array), |within| within.visit_type(&written.elem));
    }

    fn visit_trait_bound(&mut self, bound: &'node TraitBound) {
        self.spoken = Spoken::Trait;
        visit::visit_trait_bound(self, bound);
    }
}

impl Mutability {
    fn of(mutability: Option<Token![mut]>) -> Mutability {
        mutability.map_or(Mutability::Shared, |_mutable| Mutability::Mutable)
    }
}

impl Rooting {
    fn of(leading: Option<Token![::]>) -> Rooting {
        leading.map_or(Rooting::Relative, |_global| Rooting::Global)
    }
}

impl From<Path<'_>> for Spelling {
    fn from(path: Path<'_>) -> Spelling {
        Spelling { names: path.spelled(), rooting: path.rooting(), line: path.line() }
    }
}

impl Name<'_> {
    pub(crate) fn line(self) -> Line {
        Line::from(self.0.span())
    }

    pub(crate) fn known(self) -> Option<Known> {
        Known::word(self.0)
    }

    pub(crate) fn text(self) -> Named {
        Named::from(self.0)
    }
}

impl<Spelled: ?Sized + AsRef<str>> PartialEq<Spelled> for Name<'_> {
    fn eq(&self, other: &Spelled) -> bool {
        self.0 == other
    }
}

impl Word {
    pub(crate) fn line(&self) -> Line {
        Line::from(self.0.span())
    }

    pub(crate) fn known(&self) -> Option<Known> {
        Known::word(&self.0)
    }

    pub(crate) fn text(&self) -> Named {
        Named::from(&self.0)
    }
}

impl<Spelled: ?Sized + AsRef<str>> PartialEq<Spelled> for Word {
    fn eq(&self, other: &Spelled) -> bool {
        self.0 == other
    }
}

impl Text {
    fn of(literal: &LitStr) -> Text {
        Text { value: literal.value(), line: Line::from(literal.span()) }
    }
}

impl Stream {
    pub(crate) fn text(&self) -> String {
        self.0.to_string()
    }

    pub(crate) fn trees(&self) -> Vec<Token> {
        self.0.clone().into_iter().map(Token::of).collect()
    }

    pub(crate) fn levels(&self) -> Vec<Vec<Token>> {
        Tokens::streams(self.0.clone()).into_iter().map(|stream| stream.into_iter().map(Token::of).collect()).collect()
    }

    pub(crate) fn test_mark(&self) -> Option<TestMark> {
        TestMark::among(&TestMark::written(self.0.clone())).map(|_marked| TestMark)
    }
}

impl Token {
    fn of(tree: TokenTree) -> Token {
        match tree {
            TokenTree::Ident(ident) => Token::Word(Word(ident)),
            TokenTree::Punct(punct) => Token::Mark(punct.as_char()),
            TokenTree::Literal(literal) => Token::Literal(Lexeme(literal)),
            TokenTree::Group(_group) => Token::Group,
        }
    }
}

impl Lexeme {
    pub(crate) fn text(&self) -> Option<String> {
        match Lit::new(self.0.clone()) {
            Lit::Str(text) => Some(text.value()),
            _ => None,
        }
    }
}

impl<'node> Function<'node> {
    pub(crate) fn held(self) -> Held {
        match self.0 {
            Defined::Free(_) => Held::Free,
            Defined::Member(_) => Held::Member,
            Defined::Declared(_) => Held::Declared,
        }
    }

    pub(crate) fn attributes(self) -> Attributes<'node> {
        match self.0 {
            Defined::Free(function) => Attributes(&function.attrs),
            Defined::Member(function) => Attributes(&function.attrs),
            Defined::Declared(function) => Attributes(&function.attrs),
        }
    }

    pub(crate) fn visibility(self) -> Visibility {
        match self.0 {
            Defined::Free(function) => Visibility::of(&function.vis),
            Defined::Member(function) => Visibility::of(&function.vis),
            Defined::Declared(_) => Visibility::Private,
        }
    }

    pub(crate) fn signature(self) -> Signature<'node> {
        match self.0 {
            Defined::Free(function) => Signature(&function.sig),
            Defined::Member(function) => Signature(&function.sig),
            Defined::Declared(function) => Signature(&function.sig),
        }
    }
}

impl<'node> From<&'node ItemFn> for Function<'node> {
    fn from(function: &'node ItemFn) -> Function<'node> {
        Function(Defined::Free(function))
    }
}

impl<'node> From<&'node ImplItemFn> for Function<'node> {
    fn from(function: &'node ImplItemFn) -> Function<'node> {
        Function(Defined::Member(function))
    }
}

impl<'node> From<&'node TraitItemFn> for Function<'node> {
    fn from(function: &'node TraitItemFn) -> Function<'node> {
        Function(Defined::Declared(function))
    }
}

impl<'node> Constant<'node> {
    pub(crate) fn name(self) -> Name<'node> {
        match self.0 {
            Valued::Item(constant) => Name(&constant.ident),
            Valued::Member(constant) => Name(&constant.ident),
        }
    }

    pub(crate) fn value(self) -> Expr<'node> {
        match self.0 {
            Valued::Item(constant) => Expr(&constant.expr),
            Valued::Member(constant) => Expr(&constant.expr),
        }
    }
}

impl<'node> From<&'node ItemConst> for Constant<'node> {
    fn from(constant: &'node ItemConst) -> Constant<'node> {
        Constant(Valued::Item(constant))
    }
}

impl<'node> From<&'node ImplItemConst> for Constant<'node> {
    fn from(constant: &'node ImplItemConst) -> Constant<'node> {
        Constant(Valued::Member(constant))
    }
}

impl Loop<'_> {
    pub(crate) fn looping(self) -> Looping {
        match self.0 {
            Looped::Loop(_) => Looping::Loop,
            Looped::For(_) => Looping::For,
            Looped::While(_) => Looping::While,
        }
    }

    pub(crate) fn line(self) -> Line {
        Line::from(match self.0 {
            Looped::Loop(looped) => looped.loop_token.span,
            Looped::For(looped) => looped.for_token.span,
            Looped::While(looped) => looped.while_token.span,
        })
    }
}

impl<'node> From<&'node ExprLoop> for Loop<'node> {
    fn from(looped: &'node ExprLoop) -> Loop<'node> {
        Loop(Looped::Loop(looped))
    }
}

impl<'node> From<&'node ExprForLoop> for Loop<'node> {
    fn from(looped: &'node ExprForLoop) -> Loop<'node> {
        Loop(Looped::For(looped))
    }
}

impl<'node> From<&'node ExprWhile> for Loop<'node> {
    fn from(looped: &'node ExprWhile) -> Loop<'node> {
        Loop(Looped::While(looped))
    }
}

impl<'node> From<&'node VisRestricted> for Restricted<'node> {
    fn from(_: &'node VisRestricted) -> Restricted<'node> {
        Restricted(PhantomData)
    }
}

impl<'node> Type<'node> {
    pub(crate) fn leaves(self) -> Vec<Leaf<'node>> {
        Pathing::of(|written| written.visit_type(self.0)).found
    }
}

impl Walkable for Type<'_> {
    fn walked_by<Visitor: for<'ast> Visit<'ast>>(self, visitor: &mut Visitor) {
        visitor.visit_type(self.0);
    }
}

impl Walkable for Generics<'_> {
    fn walked_by<Visitor: for<'ast> Visit<'ast>>(self, visitor: &mut Visitor) {
        visitor.visit_generics(self.0);
    }
}

impl Invoked {
    pub(crate) fn of(invocation: &RawMacro) -> Invoked {
        match Known::of(&invocation.path) {
            Some(Known::MacroRules) => Invoked::Defining,
            Some(_) | None => Invoked::Calling,
        }
    }
}

impl Reach {
    pub(crate) fn and(self, inner: Reach) -> Reach {
        match self {
            Reach::Exported => inner,
            Reach::Internal => Reach::Internal,
        }
    }
}

impl<'tree> Under<'tree> {
    fn deeper(&self) -> Vec<Under<'tree>> {
        match self.tree {
            UseTree::Path(segment) => {
                let longer: Vec<Name<'tree>> = self.path.iter().copied().chain([Name(&segment.ident)]).collect();
                vec![Under { path: longer, tree: &segment.tree }]
            }
            UseTree::Group(group) => {
                group.items.iter().map(|item| Under { path: self.path.clone(), tree: item }).collect()
            }
            UseTree::Name(_) | UseTree::Rename(_) | UseTree::Glob(_) => Vec::new(),
        }
    }

    fn leaf(self) -> Option<UseLeaf<'tree>> {
        let (end, taken) = match self.tree {
            UseTree::Name(name) => {
                (UseEnd { original: Some(Name(&name.ident)), bound: Some(Name(&name.ident)) }, Taken::Named)
            }
            UseTree::Rename(rename) => {
                (UseEnd { original: Some(Name(&rename.ident)), bound: Some(Name(&rename.rename)) }, Taken::Named)
            }
            UseTree::Glob(_) => (UseEnd::default(), Taken::Whole),
            UseTree::Path(_) | UseTree::Group(_) => return None,
        };
        Some(UseLeaf { path: self.path, end, taken })
    }
}

impl<'tree> UseLeaf<'tree> {
    fn of_tree(root: &'tree UseTree) -> Vec<UseLeaf<'tree>> {
        let levels = iter::successors(Some(vec![Under { path: Vec::new(), tree: root }]), |level| {
            let deeper: Vec<Under<'tree>> = level.iter().flat_map(Under::deeper).collect();
            match deeper.as_slice() {
                [] => None,
                [_, ..] => Some(deeper),
            }
        });
        levels.flatten().filter_map(Under::leaf).collect()
    }

    pub(crate) fn spelling(&self, item: Use<'_>) -> Spelling {
        let outer = UseLeaf::outer(self.end.original);
        let named: Vec<Name<'tree>> = self.path.iter().copied().chain(outer).collect();
        Spelling {
            line: named.last().map_or(item.line(), |last| last.line()),
            names: named.into_iter().map(Name::text).collect(),
            rooting: item.rooting(),
        }
    }

    pub(crate) fn bound(&self) -> Option<Name<'tree>> {
        UseLeaf::outer(self.end.bound).or_else(|| self.path.last().copied())
    }

    fn outer(end: Option<Name<'tree>>) -> Option<Name<'tree>> {
        end.filter(|name| name.known() != Some(Known::Own))
    }
}

impl Path<'_> {
    pub(crate) fn parsed(written: &str) -> Option<Vec<Named>> {
        let path = parse_str::<RawPath>(written).ignoring(Ignored::Unparsed)?;
        Some(Path(&path).spelled())
    }
}

impl<'node> Attributes<'node> {
    pub(crate) fn named(self, name: Known) -> impl Iterator<Item = Attribute<'node>> {
        self.iter().filter(move |attribute| attribute.known() == Some(name))
    }

    pub(crate) fn derives(self, name: Known) -> Vec<Word> {
        self.named(name).flat_map(Attribute::names).collect()
    }

    pub(crate) fn text(self, name: Known) -> Option<Text> {
        self.iter().find_map(|attribute| attribute.text(name))
    }
}

impl Attribute<'_> {
    pub(crate) fn derived(self) -> Vec<Spelling> {
        let paths =
            Some(self.0).filter(|attribute| Known::of(attribute.path()) == Some(Known::Derive)).and_then(|listed| {
                let parsed = listed.parse_args_with(Punctuated::<RawPath, Token![,]>::parse_terminated);
                parsed.ignoring(Ignored::Unparsed)
            });
        paths.map_or_default(|each| each.iter().map(|path| Spelling::from(Path(path))).collect())
    }

    pub(crate) fn text(self, name: Known) -> Option<Text> {
        match &self.0.meta {
            Meta::NameValue(MetaNameValue {
                path, value: RawExpr::Lit(ExprLit { lit: Lit::Str(text), .. }), ..
            }) if Known::of(path) == Some(name) => Some(Text::of(text)),
            Meta::NameValue(_) | Meta::Path(_) | Meta::List(_) => None,
        }
    }

    pub(crate) fn assigned<Read>(self, key: Known, read: impl FnMut(Expr<'_>) -> Option<Read>) -> Option<Read> {
        let metas =
            self.0.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated).ignoring(Ignored::Unparsed)?;
        let values = metas.iter().filter_map(|meta| match meta {
            Meta::NameValue(pair) if Known::of(&pair.path) == Some(key) => Some(Expr(&pair.value)),
            Meta::NameValue(_) | Meta::Path(_) | Meta::List(_) => None,
        });
        values.into_iter().find_map(read)
    }
}

impl Macro<'_> {
    pub(crate) fn absolutes(self) -> Vec<Absolute> {
        self.tokens()
            .levels()
            .iter()
            .flat_map(|level| {
                let suffixes =
                    iter::successors(Some(level.as_slice()), |rest| rest.split_first().map(|(_, tail)| tail));
                suffixes.filter_map(Absolute::read).collect::<Vec<Absolute>>()
            })
            .collect()
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Absolute {
    pub root: Named,
    pub leaf: Named,
}

impl Absolute {
    const COLON: char = ':';

    fn read(tokens: &[Token]) -> Option<Absolute> {
        let colon = Absolute::COLON;
        match tokens {
            [
                Token::Mark(a),
                Token::Mark(b),
                Token::Word(root),
                Token::Mark(c),
                Token::Mark(d),
                Token::Word(leaf),
                ..,
            ] if [a, b, c, d].into_iter().all(|mark| *mark == colon) => {
                Some(Absolute { root: root.text(), leaf: leaf.text() })
            }
            _ => None,
        }
    }
}
