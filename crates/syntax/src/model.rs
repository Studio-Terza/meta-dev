use std::iter;
use std::marker::PhantomData;
use std::ops::RangeInclusive;
use std::ptr;

use invariants::Ignoring;
use proc_macro2::{Ident, TokenStream, TokenTree};
use quote::{ToTokens, quote};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{LitStr, Token};

use crate::gate::{Gate, TestMark};
use crate::ignored::Ignored;
use crate::tokens::{Rebuilt, Tokens};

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

    File(file: syn::File) {
        items -> Items<'node> = Items(&file.items);
    }

    Items(items: [syn::Item]) {
        iter -> impl Iterator<Item = Item<'node>> = items.iter().map(Item);
    }

    Item(item: syn::Item) {
        head -> Option<Head<'node>> = Head::of(item);
        import -> Option<Use<'node>> = match item {
            syn::Item::Use(used) => Some(Use(used)),
            _ => None,
        };
        module -> Option<Module<'node>> = match item {
            syn::Item::Mod(module) => Some(Module(module)),
            _ => None,
        };
    }

    Module(module: syn::ItemMod) {
        attributes -> Attributes<'node> = Attributes(&module.attrs);
        visibility -> Visibility = Visibility::of(&module.vis);
        name -> Name<'node> = Name(&module.ident);
        items -> Option<Items<'node>> = module.content.as_ref().map(|(_, items)| Items(items));
        lines -> usize = module.span().end().line - module.span().start().line + 1;
    }

    Use(item: syn::ItemUse) {
        leaves -> Vec<UseLeaf<'node>> = UseLeaf::of_tree(&item.tree);
        visibility -> Visibility = Visibility::of(&item.vis);
        line -> usize = item.use_token.span.start().line;
        rooting -> Rooting = Rooting::of(item.leading_colon);
    }

    Impl(item: syn::ItemImpl) {
        attributes -> Attributes<'node> = Attributes(&item.attrs);
        implemented -> Option<Path<'node>> = item.trait_.as_ref().map(|(_, path, _)| Path(path));
        ty -> Type<'node> = Type(&item.self_ty);
        generics -> Generics<'node> = Generics(&item.generics);
        members -> impl Iterator<Item = Head<'node>> = item.items.iter().filter_map(Head::member);
        associated -> impl Iterator<Item = Type<'node>> = item.items.iter().filter_map(|member| match member {
            syn::ImplItem::Type(associated) => Some(Type(&associated.ty)),
            _ => None,
        });
        line -> usize = item.impl_token.span.start().line;
        close -> usize = item.brace_token.span.close().start().line;
    }

    Trait(item: syn::ItemTrait) {
        name -> Name<'node> = Name(&item.ident);
        generics -> Generics<'node> = Generics(&item.generics);
        line -> usize = item.trait_token.span.start().line;
        close -> usize = item.brace_token.span.close().start().line;
        actions -> usize = item
            .items
            .iter()
            .filter(|member| matches!(member, syn::TraitItem::Fn(_) | syn::TraitItem::Const(_)))
            .count();
    }

    Struct(item: syn::ItemStruct) {
        attributes -> Attributes<'node> = Attributes(&item.attrs);
        name -> Name<'node> = Name(&item.ident);
        generics -> Generics<'node> = Generics(&item.generics);
        fields -> impl Iterator<Item = Field<'node>> = item.fields.iter().map(Field);
    }

    Enum(item: syn::ItemEnum) {
        name -> Name<'node> = Name(&item.ident);
        generics -> Generics<'node> = Generics(&item.generics);
        fields -> impl Iterator<Item = Field<'node>> =
            item.variants.iter().flat_map(|variant| variant.fields.iter().map(Field));
    }

    Field(field: syn::Field) {
        attributes -> Attributes<'node> = Attributes(&field.attrs);
        visibility -> Visibility = Visibility::of(&field.vis);
        ty -> Type<'node> = Type(&field.ty);
        line -> usize = field.ident.as_ref().map_or_else(|| field.ty.span(), Ident::span).start().line;
    }

    Alias(item: syn::ItemType) {
        name -> Name<'node> = Name(&item.ident);
        ty -> Type<'node> = Type(&item.ty);
    }

    MacroItem(item: syn::ItemMacro) {
        name -> Option<Name<'node>> = item.ident.as_ref().map(Name);
        invocation -> Macro<'node> = Macro(&item.mac);
    }

    Signature(signature: syn::Signature) {
        name -> Name<'node> = Name(&signature.ident);
        constness -> Constness = signature.constness.map_or(Constness::Runtime, |_const| Constness::Const);
        parameters -> impl Iterator<Item = Parameter<'node>> =
            signature.inputs.iter().filter_map(|input| match input {
                syn::FnArg::Typed(typed) => Some(Parameter(typed)),
                syn::FnArg::Receiver(_) => None,
            });
        receiver -> Receiver = Receiver::of(signature.inputs.first());
        output -> Option<Type<'node>> = match &signature.output {
            syn::ReturnType::Type(_, returned) => Some(Type(returned)),
            syn::ReturnType::Default => None,
        };
        generics -> Generics<'node> = Generics(&signature.generics);
        shape -> Stream = {
            let taken = signature.inputs.iter().filter_map(|input| match input {
                syn::FnArg::Typed(typed) => Some(&typed.ty),
                syn::FnArg::Receiver(_) => None,
            });
            let output = &signature.output;
            Stream(quote!(#(#taken),* #output))
        };
    }

    Parameter(parameter: syn::PatType) {
        ty -> Type<'node> = Type(&parameter.ty);
        binding -> Option<Name<'node>> = match &*parameter.pat {
            syn::Pat::Ident(bound) => Some(Name(&bound.ident)),
            _ => None,
        };
        line -> usize = parameter.pat.span().start().line;
    }

    Generics(generics: syn::Generics) {
        line -> usize = generics.span().start().line;
        names -> Vec<String> = generics.type_params().map(|parameter| parameter.ident.to_string()).collect();
    }

    Block(block: syn::Block) {
        statements -> impl ExactSizeIterator<Item = Statement<'node>> = block.stmts.iter().map(Statement);
    }

    Statement(statement: syn::Stmt) {
        expr -> Option<Expr<'node>> = match statement {
            syn::Stmt::Expr(expr, _) => Some(Expr(expr)),
            syn::Stmt::Local(_) | syn::Stmt::Item(_) | syn::Stmt::Macro(_) => None,
        };
        ending -> Ending = match statement {
            syn::Stmt::Expr(_, None) => Ending::Open,
            syn::Stmt::Expr(_, Some(_)) | syn::Stmt::Local(_) | syn::Stmt::Item(_) | syn::Stmt::Macro(_) => {
                Ending::Closed
            }
        };
        line -> usize = statement.span().start().line;
    }

    Local(local: syn::Local) {
        pattern -> Pattern<'node> = Pattern(&local.pat);
        init -> Option<Expr<'node>> = local.init.as_ref().map(|init| Expr(&init.expr));
        line -> usize = local.let_token.span.start().line;
        id -> Identity = Identity::of(local);
    }

    Expr(expr: syn::Expr) {
        kind -> ExprKind<'node> = ExprKind::of(expr);
        line -> usize = expr.span().start().line;
        id -> Identity = Identity::of(expr);
    }

    Call(call: syn::ExprCall) {
        func -> Expr<'node> = Expr(&call.func);
        args -> impl ExactSizeIterator<Item = Expr<'node>> = call.args.iter().map(Expr);
    }

    MethodCall(call: syn::ExprMethodCall) {
        receiver -> Expr<'node> = Expr(&call.receiver);
        method -> Name<'node> = Name(&call.method);
        args -> impl ExactSizeIterator<Item = Expr<'node>> = call.args.iter().map(Expr);
    }

    Literal(literal: syn::ExprLit) {
        kind -> LiteralKind = match &literal.lit {
            syn::Lit::Str(text) => LiteralKind::Text(Text::of(text)),
            syn::Lit::Int(integer) => LiteralKind::Integer(integer.base10_digits().to_owned()),
            syn::Lit::Bool(_) => LiteralKind::Flag,
            _ => LiteralKind::Other,
        };
    }

    Reference(reference: syn::ExprReference) {
        expr -> Expr<'node> = Expr(&reference.expr);
        mutability -> Mutability = Mutability::of(reference.mutability);
    }

    Elements(elements: Punctuated<syn::Expr, Token![,]>) {
        iter -> impl ExactSizeIterator<Item = Expr<'node>> = elements.iter().map(Expr);
    }

    Built(built: syn::ExprStruct) {
        values -> impl Iterator<Item = Expr<'node>> = built.fields.iter().map(|field| Expr(&field.expr));
    }

    Match(matched: syn::ExprMatch) {
        arms -> impl Iterator<Item = Arm<'node>> = matched.arms.iter().map(Arm);
    }

    Arm(arm: syn::Arm) {
        pattern -> Pattern<'node> = Pattern(&arm.pat);
        body -> Expr<'node> = Expr(&arm.body);
        guard -> Option<Expr<'node>> = arm.guard.as_ref().map(|(_, guard)| Expr(guard));
    }

    If(branch: syn::ExprIf) {
        line -> usize = branch.if_token.span.start().line;
        then_block -> Block<'node> = Block(&branch.then_branch);
        otherwise -> Option<Expr<'node>> = branch.else_branch.as_ref().map(|(_, otherwise)| Expr(otherwise));
    }

    Assign(assign: syn::ExprAssign) {
        target -> Expr<'node> = Expr(&assign.left);
        line -> usize = assign.eq_token.span.start().line;
    }

    Binary(binary: syn::ExprBinary) {
        target -> Expr<'node> = Expr(&binary.left);
        compound -> Option<usize> = Some(binary.op)
            .filter(|op| {
                matches!(
                    op,
                    syn::BinOp::AddAssign(_)
                        | syn::BinOp::SubAssign(_)
                        | syn::BinOp::MulAssign(_)
                        | syn::BinOp::DivAssign(_)
                        | syn::BinOp::RemAssign(_)
                        | syn::BinOp::BitXorAssign(_)
                        | syn::BinOp::BitAndAssign(_)
                        | syn::BinOp::BitOrAssign(_)
                        | syn::BinOp::ShlAssign(_)
                        | syn::BinOp::ShrAssign(_)
                )
            })
            .map(|op| op.span().start().line);
    }

    Pattern(pattern: syn::Pat) {
        kind -> PatternKind<'node> = match pattern {
            syn::Pat::Ident(binding) => PatternKind::Binding(Binding(binding)),
            syn::Pat::Path(path) => PatternKind::Path(Path(&path.path)),
            syn::Pat::Or(alternatives) => PatternKind::Or(Alternatives(alternatives)),
            _ => PatternKind::Other,
        };
    }

    Binding(binding: syn::PatIdent) {
        name -> Name<'node> = Name(&binding.ident);
        mutability -> Mutability = Mutability::of(binding.mutability);
    }

    Alternatives(alternatives: syn::PatOr) {
        iter -> impl Iterator<Item = Pattern<'node>> = alternatives.cases.iter().map(Pattern);
    }

    Lifetime(parameter: syn::LifetimeParam) {
        name -> Name<'node> = Name(&parameter.lifetime.ident);
    }

    TraitObject(object: syn::TypeTraitObject) {
        line -> Option<usize> = object.dyn_token.map(|keyword| keyword.span.start().line);
    }

    TypePath(written: syn::TypePath) {
        path -> Path<'node> = Path(&written.path);
    }

    Tuple(tuple: syn::TypeTuple) {
        width -> usize = tuple.elems.len();
    }

    Type(ty: syn::Type) {
        bare -> Type<'node> = Type(Tokens::bare(ty));
        path -> Option<Path<'node>> = match ty {
            syn::Type::Path(written) if written.qself.is_none() => Some(Path(&written.path)),
            _ => None,
        };
        last -> Option<Segment<'node>> = Type(ty).path().and_then(|path| path.0.segments.last().map(Segment));
        tuple -> Option<Tuple<'node>> = match ty {
            syn::Type::Tuple(tuple) => Some(Tuple(tuple)),
            _ => None,
        };
        mutable -> Option<Type<'node>> = match ty {
            syn::Type::Reference(reference) => reference.mutability.map(|_mutable| Type(&reference.elem)),
            _ => None,
        };
        line -> usize = ty.span().start().line;
        tokens -> Stream = Stream(ty.to_token_stream());
    }

    Path(path: syn::Path) {
        names -> impl DoubleEndedIterator<Item = Name<'node>> + ExactSizeIterator =
            path.segments.iter().map(|segment| Name(&segment.ident));
        segments -> impl Iterator<Item = Segment<'node>> = path.segments.iter().map(Segment);
        last -> Option<Segment<'node>> = path.segments.last().map(Segment);
        single -> Option<Name<'node>> = path.get_ident().map(Name);
        spelled -> Vec<String> = path.segments.iter().map(|segment| segment.ident.to_string()).collect();
        written -> String = path.to_token_stream().to_string();
        line -> usize = path.span().start().line;
        rooting -> Rooting = Rooting::of(path.leading_colon);
    }

    Segment(segment: syn::PathSegment) {
        name -> Name<'node> = Name(&segment.ident);
        types -> impl Iterator<Item = Type<'node>> = {
            let angled = match &segment.arguments {
                syn::PathArguments::AngleBracketed(angled) => Some(angled.args.iter()),
                syn::PathArguments::None | syn::PathArguments::Parenthesized(_) => None,
            };
            angled.into_iter().flatten().filter_map(|argument| match argument {
                syn::GenericArgument::Type(written) => Some(Type(written)),
                _ => None,
            })
        };
    }

    Attributes(attributes: [syn::Attribute]) {
        gate -> Gate = Gate::of(attributes);
        test_mark -> Option<TestMark> = TestMark::among(attributes).map(|_marked| TestMark);
        iter -> impl Iterator<Item = Attribute<'node>> = attributes.iter().map(Attribute);
    }

    Attribute(attribute: syn::Attribute) {
        path -> Path<'node> = Path(attribute.path());
        listed -> Option<Stream> = match &attribute.meta {
            syn::Meta::List(list) => Some(Stream(list.tokens.clone())),
            syn::Meta::Path(_) | syn::Meta::NameValue(_) => None,
        };
        names -> Vec<Word> = attribute
            .parse_args_with(Punctuated::<syn::Meta, Token![,]>::parse_terminated)
            .ignoring(Ignored::Unparsed)
            .map_or_default(|metas| {
                metas.iter().filter_map(|meta| meta.path().segments.last()).map(|last| Word(last.ident.clone())).collect()
            });
        line -> usize = attribute.span().start().line;
    }

    Macro(invocation: syn::Macro) {
        path -> Path<'node> = Path(&invocation.path);
        tokens -> Stream = Stream(invocation.tokens.clone());
        line -> usize = invocation.bang_token.span.start().line;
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
    If(If<'node>),
    Macro(Macro<'node>),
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
    Binding(Binding<'node>),
    Path(Path<'node>),
    Or(Alternatives<'node>),
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Visibility {
    Public(usize),
    Restricted(usize),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Looping {
    Loop,
    For,
    While,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mutability {
    Mutable,
    Shared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Constness {
    Const,
    Runtime,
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
    tree: &'tree syn::UseTree,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct UseEnd<'tree> {
    pub original: Option<Name<'tree>>,
    pub bound: Option<Name<'tree>>,
}

#[derive(Debug)]
pub(crate) struct UseLeaf<'tree> {
    path: Vec<Name<'tree>>,
    end: UseEnd<'tree>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Identity(*const ());

#[derive(Clone, Copy, Debug)]
pub(crate) struct Name<'node>(&'node Ident);

#[derive(Clone, Debug)]
pub(crate) struct Word(Ident);

#[derive(Clone, Debug)]
pub(crate) struct Text {
    pub value: String,
    pub line: usize,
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
    Group(Stream),
}

#[derive(Clone, Debug)]
pub(crate) struct Lexeme(proc_macro2::Literal);

#[derive(Clone, Copy, Debug)]
enum Defined<'node> {
    Free(&'node syn::ItemFn),
    Member(&'node syn::ImplItemFn),
    Declared(&'node syn::TraitItemFn),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Function<'node>(Defined<'node>);

#[derive(Clone, Copy, Debug)]
enum Valued<'node> {
    Item(&'node syn::ItemConst),
    Member(&'node syn::ImplItemConst),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Constant<'node>(Valued<'node>);

#[derive(Clone, Copy, Debug)]
enum Looped<'node> {
    Loop(&'node syn::ExprLoop),
    For(&'node syn::ExprForLoop),
    While(&'node syn::ExprWhile),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Loop<'node>(Looped<'node>);

#[derive(Clone, Copy, Debug)]
pub(crate) struct Restricted<'node>(PhantomData<&'node syn::VisRestricted>);

impl<'node> ExprKind<'node> {
    fn of(expr: &'node syn::Expr) -> ExprKind<'node> {
        match expr {
            syn::Expr::Path(path) => ExprKind::Path(Path(&path.path)),
            syn::Expr::Call(call) => ExprKind::Call(Call(call)),
            syn::Expr::MethodCall(call) => ExprKind::MethodCall(MethodCall(call)),
            syn::Expr::Lit(literal) => ExprKind::Lit(Literal(literal)),
            syn::Expr::Paren(paren) => ExprKind::Paren(Expr(&paren.expr)),
            syn::Expr::Reference(reference) => ExprKind::Reference(Reference(reference)),
            syn::Expr::Field(field) => ExprKind::Field(Expr(&field.base)),
            syn::Expr::Index(index) => ExprKind::Index(Expr(&index.expr)),
            syn::Expr::Tuple(tuple) => ExprKind::Tuple(Elements(&tuple.elems)),
            syn::Expr::Array(array) => ExprKind::Array(Elements(&array.elems)),
            syn::Expr::Struct(built) => ExprKind::Struct(Built(built)),
            syn::Expr::Match(matched) => ExprKind::Match(Match(matched)),
            syn::Expr::If(branch) => ExprKind::If(If(branch)),
            syn::Expr::Macro(invocation) => ExprKind::Macro(Macro(&invocation.mac)),
            _ => ExprKind::Other,
        }
    }
}

impl<'node> Head<'node> {
    fn of(item: &'node syn::Item) -> Option<Head<'node>> {
        let head = match item {
            syn::Item::Const(constant) => Some((&constant.attrs, &constant.vis, Some(&constant.ident))),
            syn::Item::Enum(declared) => Some((&declared.attrs, &declared.vis, Some(&declared.ident))),
            syn::Item::Fn(function) => Some((&function.attrs, &function.vis, Some(&function.sig.ident))),
            syn::Item::Mod(module) => Some((&module.attrs, &module.vis, Some(&module.ident))),
            syn::Item::Static(declared) => Some((&declared.attrs, &declared.vis, Some(&declared.ident))),
            syn::Item::Struct(declared) => Some((&declared.attrs, &declared.vis, Some(&declared.ident))),
            syn::Item::Trait(declared) => Some((&declared.attrs, &declared.vis, Some(&declared.ident))),
            syn::Item::TraitAlias(declared) => Some((&declared.attrs, &declared.vis, Some(&declared.ident))),
            syn::Item::Type(declared) => Some((&declared.attrs, &declared.vis, Some(&declared.ident))),
            syn::Item::Union(declared) => Some((&declared.attrs, &declared.vis, Some(&declared.ident))),
            syn::Item::Use(import) => Some((&import.attrs, &import.vis, None)),
            _ => None,
        };
        head.map(|(attributes, visibility, name)| Head {
            attributes: Attributes(attributes),
            visibility: Visibility::of(visibility),
            name: name.map(Name),
        })
    }

    fn member(member: &'node syn::ImplItem) -> Option<Head<'node>> {
        let head = match member {
            syn::ImplItem::Const(constant) => Some((&constant.attrs, &constant.vis, &constant.ident)),
            syn::ImplItem::Fn(function) => Some((&function.attrs, &function.vis, &function.sig.ident)),
            syn::ImplItem::Type(alias) => Some((&alias.attrs, &alias.vis, &alias.ident)),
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
    pub(crate) fn of(visibility: &syn::Visibility) -> Visibility {
        match visibility {
            syn::Visibility::Public(token) => Visibility::Public(token.span.start().line),
            syn::Visibility::Restricted(restricted) => Visibility::Restricted(restricted.pub_token.span.start().line),
            syn::Visibility::Inherited => Visibility::Private,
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
    pub(crate) fn spelled(self) -> &'static str {
        self.into()
    }

    fn of(argument: Option<&syn::FnArg>) -> Receiver {
        match argument {
            Some(syn::FnArg::Receiver(receiver)) => match (&receiver.reference, &receiver.mutability) {
                (None, _) => Receiver::Consumed,
                (Some(_), None) => Receiver::Observed,
                (Some(_), Some(_)) => Receiver::Transitioned,
            },
            Some(syn::FnArg::Typed(_)) | None => Receiver::Detached,
        }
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

impl Identity {
    fn of<Node>(node: &Node) -> Identity {
        Identity(ptr::from_ref(node).cast())
    }
}

impl Name<'_> {
    pub(crate) fn line(self) -> usize {
        self.0.span().start().line
    }

    pub(crate) fn text(self) -> String {
        self.0.to_string()
    }
}

impl<Spelled: ?Sized + AsRef<str>> PartialEq<Spelled> for Name<'_> {
    fn eq(&self, other: &Spelled) -> bool {
        self.0 == other
    }
}

impl PartialEq for Name<'_> {
    fn eq(&self, other: &Name<'_>) -> bool {
        self.0 == other.0
    }
}

impl Word {
    pub(crate) fn line(&self) -> usize {
        self.0.span().start().line
    }

    pub(crate) fn text(&self) -> String {
        self.0.to_string()
    }
}

impl<Spelled: ?Sized + AsRef<str>> PartialEq<Spelled> for Word {
    fn eq(&self, other: &Spelled) -> bool {
        self.0 == other
    }
}

impl Text {
    fn of(literal: &LitStr) -> Text {
        Text { value: literal.value(), line: literal.span().start().line }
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

    pub(crate) fn replaced(&self, word: &str, with: &Stream) -> Stream {
        Stream(Tokens::rebuilt(self.0.clone(), |trees| {
            trees
                .into_iter()
                .map(|tree| match tree {
                    TokenTree::Ident(ident) if ident == word => Rebuilt::Kept(with.0.clone()),
                    TokenTree::Group(group) => Rebuilt::Nested(group.delimiter(), group.stream()),
                    TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => Rebuilt::Leaf(tree),
                })
                .collect()
        }))
    }

    pub(crate) fn test_mark(&self) -> Option<TestMark> {
        TestMark::written(self.0.clone()).iter().find_map(TestMark::on).map(|_marked| TestMark)
    }
}

impl Token {
    fn of(tree: TokenTree) -> Token {
        match tree {
            TokenTree::Ident(ident) => Token::Word(Word(ident)),
            TokenTree::Punct(punct) => Token::Mark(punct.as_char()),
            TokenTree::Literal(literal) => Token::Literal(Lexeme(literal)),
            TokenTree::Group(group) => Token::Group(Stream(group.stream())),
        }
    }
}

impl Lexeme {
    pub(crate) fn text(&self) -> Option<String> {
        match syn::Lit::new(self.0.clone()) {
            syn::Lit::Str(text) => Some(text.value()),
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

    pub(crate) fn body(self) -> Option<Block<'node>> {
        match self.0 {
            Defined::Free(function) => Some(Block(&function.block)),
            Defined::Member(function) => Some(Block(&function.block)),
            Defined::Declared(function) => function.default.as_ref().map(Block),
        }
    }

    pub(crate) fn lines(self) -> RangeInclusive<usize> {
        let (start, end) = match self.0 {
            Defined::Free(function) => (function.sig.fn_token.span, function.block.brace_token.span.close()),
            Defined::Member(function) => (function.sig.fn_token.span, function.block.brace_token.span.close()),
            Defined::Declared(function) => (
                function.sig.fn_token.span,
                function.default.as_ref().map_or_else(
                    || function.semi_token.map_or(function.sig.fn_token.span, |semi| semi.span),
                    |block| block.brace_token.span.close(),
                ),
            ),
        };
        start.start().line..=end.start().line
    }
}

impl<'node> From<&'node syn::ItemFn> for Function<'node> {
    fn from(function: &'node syn::ItemFn) -> Function<'node> {
        Function(Defined::Free(function))
    }
}

impl<'node> From<&'node syn::ImplItemFn> for Function<'node> {
    fn from(function: &'node syn::ImplItemFn) -> Function<'node> {
        Function(Defined::Member(function))
    }
}

impl<'node> From<&'node syn::TraitItemFn> for Function<'node> {
    fn from(function: &'node syn::TraitItemFn) -> Function<'node> {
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

impl<'node> From<&'node syn::ItemConst> for Constant<'node> {
    fn from(constant: &'node syn::ItemConst) -> Constant<'node> {
        Constant(Valued::Item(constant))
    }
}

impl<'node> From<&'node syn::ImplItemConst> for Constant<'node> {
    fn from(constant: &'node syn::ImplItemConst) -> Constant<'node> {
        Constant(Valued::Member(constant))
    }
}

impl<'node> Loop<'node> {
    pub(crate) fn looping(self) -> Looping {
        match self.0 {
            Looped::Loop(_) => Looping::Loop,
            Looped::For(_) => Looping::For,
            Looped::While(_) => Looping::While,
        }
    }

    pub(crate) fn line(self) -> usize {
        let keyword = match self.0 {
            Looped::Loop(looped) => looped.loop_token.span,
            Looped::For(looped) => looped.for_token.span,
            Looped::While(looped) => looped.while_token.span,
        };
        keyword.start().line
    }

    pub(crate) fn body(self) -> Block<'node> {
        match self.0 {
            Looped::Loop(looped) => Block(&looped.body),
            Looped::For(looped) => Block(&looped.body),
            Looped::While(looped) => Block(&looped.body),
        }
    }
}

impl<'node> From<&'node syn::ExprLoop> for Loop<'node> {
    fn from(looped: &'node syn::ExprLoop) -> Loop<'node> {
        Loop(Looped::Loop(looped))
    }
}

impl<'node> From<&'node syn::ExprForLoop> for Loop<'node> {
    fn from(looped: &'node syn::ExprForLoop) -> Loop<'node> {
        Loop(Looped::For(looped))
    }
}

impl<'node> From<&'node syn::ExprWhile> for Loop<'node> {
    fn from(looped: &'node syn::ExprWhile) -> Loop<'node> {
        Loop(Looped::While(looped))
    }
}

impl<'node> From<&'node syn::VisRestricted> for Restricted<'node> {
    fn from(_: &'node syn::VisRestricted) -> Restricted<'node> {
        Restricted(PhantomData)
    }
}

impl<'node> Type<'node> {
    pub(crate) fn named(self, name: &str) -> Option<Segment<'node>> {
        self.last().filter(|segment| segment.name() == name)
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

impl Walkable for Block<'_> {
    fn walked_by<Visitor: for<'ast> Visit<'ast>>(self, visitor: &mut Visitor) {
        visitor.visit_block(self.0);
    }
}

impl Invoked {
    const RULES: &'static str = "macro_rules";

    pub(crate) fn of(invocation: &syn::Macro) -> Invoked {
        if invocation.path.is_ident(Invoked::RULES) { Invoked::Defining } else { Invoked::Calling }
    }
}

impl Reach {
    pub(crate) fn and(self, inner: Reach) -> Reach {
        match self {
            Reach::Exported => inner,
            Reach::Internal => Reach::Internal,
        }
    }

    pub(crate) fn exported(self) -> Option<Reach> {
        Some(self).filter(|reach| *reach == Reach::Exported)
    }
}

impl<'tree> Under<'tree> {
    fn deeper(&self) -> Vec<Under<'tree>> {
        match self.tree {
            syn::UseTree::Path(segment) => {
                let longer: Vec<Name<'tree>> = self.path.iter().copied().chain([Name(&segment.ident)]).collect();
                vec![Under { path: longer, tree: &segment.tree }]
            }
            syn::UseTree::Group(group) => {
                group.items.iter().map(|item| Under { path: self.path.clone(), tree: item }).collect()
            }
            syn::UseTree::Name(_) | syn::UseTree::Rename(_) | syn::UseTree::Glob(_) => Vec::new(),
        }
    }

    fn leaf(self) -> Option<UseLeaf<'tree>> {
        let end = match self.tree {
            syn::UseTree::Name(name) => UseEnd { original: Some(Name(&name.ident)), bound: Some(Name(&name.ident)) },
            syn::UseTree::Rename(rename) => {
                UseEnd { original: Some(Name(&rename.ident)), bound: Some(Name(&rename.rename)) }
            }
            syn::UseTree::Glob(_) => UseEnd::default(),
            syn::UseTree::Path(_) | syn::UseTree::Group(_) => return None,
        };
        Some(UseLeaf { path: self.path, end })
    }
}

impl<'tree> UseLeaf<'tree> {
    fn of_tree(root: &'tree syn::UseTree) -> Vec<UseLeaf<'tree>> {
        let levels = iter::successors(Some(vec![Under { path: Vec::new(), tree: root }]), |level| {
            let deeper: Vec<Under<'tree>> = level.iter().flat_map(Under::deeper).collect();
            match deeper.as_slice() {
                [] => None,
                [_, ..] => Some(deeper),
            }
        });
        levels.flatten().filter_map(Under::leaf).collect()
    }

    pub(crate) fn path(&self) -> &[Name<'tree>] {
        &self.path
    }

    pub(crate) fn end(&self) -> UseEnd<'tree> {
        self.end
    }
}

impl Path<'_> {
    pub(crate) fn parsed(written: &str) -> Option<Vec<String>> {
        let path = syn::parse_str::<syn::Path>(written).ignoring(Ignored::Unparsed)?;
        Some(Path(&path).spelled())
    }
}

impl<'node> Attributes<'node> {
    pub(crate) fn named(self, name: &str) -> impl Iterator<Item = Attribute<'node>> {
        self.iter().filter(move |attribute| attribute.0.path().is_ident(name))
    }

    pub(crate) fn derives(self, name: &str) -> Vec<Word> {
        self.named(name).flat_map(Attribute::names).collect()
    }

    pub(crate) fn text(self, name: &str) -> Option<Text> {
        self.iter().find_map(|attribute| attribute.text(name))
    }
}

impl Attribute<'_> {
    pub(crate) fn text(self, name: &str) -> Option<Text> {
        match &self.0.meta {
            syn::Meta::NameValue(syn::MetaNameValue {
                path,
                value: syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(text), .. }),
                ..
            }) if path.is_ident(name) => Some(Text::of(text)),
            syn::Meta::NameValue(_) | syn::Meta::Path(_) | syn::Meta::List(_) => None,
        }
    }

    pub(crate) fn assigned<Read>(self, key: &str, read: impl FnMut(Expr<'_>) -> Option<Read>) -> Option<Read> {
        let metas =
            self.0.parse_args_with(Punctuated::<syn::Meta, Token![,]>::parse_terminated).ignoring(Ignored::Unparsed)?;
        let values = metas.iter().filter_map(|meta| match meta {
            syn::Meta::NameValue(pair) if pair.path.is_ident(key) => Some(Expr(&pair.value)),
            syn::Meta::NameValue(_) | syn::Meta::Path(_) | syn::Meta::List(_) => None,
        });
        values.into_iter().find_map(read)
    }
}

impl Macro<'_> {
    pub(crate) fn arguments<Read>(self, read: impl FnOnce(Vec<Expr<'_>>) -> Option<Read>) -> Option<Read> {
        let parsed =
            self.0.parse_body_with(Punctuated::<syn::Expr, Token![,]>::parse_terminated).ignoring(Ignored::Unparsed)?;
        read(parsed.iter().map(Expr).collect())
    }

    pub(crate) fn text(self) -> Option<String> {
        self.0.parse_body::<LitStr>().ignoring(Ignored::Unparsed).map(|literal| literal.value())
    }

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
    pub root: String,
    pub leaf: String,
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
