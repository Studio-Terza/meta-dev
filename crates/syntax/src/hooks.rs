use syn::visit::{self, Visit};

use crate::model::{
    Alias, Assign, Attribute, Binary, Block, Constant, Enum, Expr, Field, File, Function, If, Impl, Item, Lifetime,
    Local, Loop, Macro, MacroItem, MethodCall, Module, Path, Restricted, Signature, Struct, Trait, TraitObject, Tuple,
    TypePath, Use, Walkable,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Descent {
    Into,
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Expanded {
    Path,
    Statements,
    Surface,
    Nothing,
}

impl Expanded {
    pub(crate) const INHERITED: Expanded = Expanded::Path;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Nodes(&'static [Node]);

impl Nodes {
    pub(crate) const fn of(read: &'static [Node]) -> Nodes {
        Nodes(read)
    }

    pub(crate) const fn reads(self, node: Node) -> Option<Node> {
        Nodes::looked(self.0, node)
    }

    const fn looked(read: &'static [Node], node: Node) -> Option<Node> {
        match read {
            [] => None,
            [first, rest @ ..] => match first.same(node) {
                Some(found) => Some(found),
                None => Nodes::looked(rest, node),
            },
        }
    }
}

impl<Entered> From<Option<Entered>> for Descent {
    fn from(entered: Option<Entered>) -> Descent {
        entered.map_or(Descent::Over, |_entered| Descent::Into)
    }
}

macro_rules! nodes {
    ($callback:ident { $($given:tt)* }) => {
        $callback! {
            $($given)*
            hooks [
                file(File) left_file,
                item(Item) left_item,
                implementation(Impl) left_implementation,
                item_trait(Trait) left_item_trait,
                function(Function) left_function,
                constant(Constant) left_constant,
                structure(Struct) left_structure,
                enumeration(Enum) left_enumeration,
                alias(Alias) left_alias,
                import(Use) left_import,
                macro_item(MacroItem) left_macro_item,
                block(Block) left_block,
                expr(Expr) left_expr,
                branch(If) left_branch,
                looped(Loop) left_looped,
                assign(Assign) left_assign,
                binary(Binary) left_binary,
                local(Local) left_local,
                lifetime(Lifetime) left_lifetime,
                path(Path) left_path,
                field(Field) left_field,
                attribute(Attribute) left_attribute,
                trait_object(TraitObject) left_trait_object,
                signature(Signature) left_signature,
                tuple(Tuple) left_tuple,
                type_path(TypePath) left_type_path,
                method_call(MethodCall) left_method_call,
                restricted(Restricted) left_restricted,
                module(Module) left_module,
            ]
            nodes [
                visit_file(syn::File) File file left_file,
                visit_item(syn::Item) Item item left_item,
                visit_item_impl(syn::ItemImpl) Impl implementation left_implementation,
                visit_item_trait(syn::ItemTrait) Trait item_trait left_item_trait,
                visit_item_fn(syn::ItemFn) Function function left_function,
                visit_impl_item_fn(syn::ImplItemFn) Function function left_function,
                visit_trait_item_fn(syn::TraitItemFn) Function function left_function,
                visit_item_const(syn::ItemConst) Constant constant left_constant,
                visit_impl_item_const(syn::ImplItemConst) Constant constant left_constant,
                visit_item_struct(syn::ItemStruct) Struct structure left_structure,
                visit_item_enum(syn::ItemEnum) Enum enumeration left_enumeration,
                visit_item_type(syn::ItemType) Alias alias left_alias,
                visit_item_use(syn::ItemUse) Use import left_import,
                visit_item_macro(syn::ItemMacro) MacroItem macro_item left_macro_item,
                visit_expr(syn::Expr) Expr expr left_expr,
                visit_expr_if(syn::ExprIf) If branch left_branch,
                visit_expr_loop(syn::ExprLoop) Loop looped left_looped,
                visit_expr_for_loop(syn::ExprForLoop) Loop looped left_looped,
                visit_expr_while(syn::ExprWhile) Loop looped left_looped,
                visit_expr_assign(syn::ExprAssign) Assign assign left_assign,
                visit_expr_binary(syn::ExprBinary) Binary binary left_binary,
                visit_local(syn::Local) Local local left_local,
                visit_lifetime_param(syn::LifetimeParam) Lifetime lifetime left_lifetime,
                visit_path(syn::Path) Path path left_path,
                visit_field(syn::Field) Field field left_field,
                visit_attribute(syn::Attribute) Attribute attribute left_attribute,
                visit_type_trait_object(syn::TypeTraitObject) TraitObject trait_object left_trait_object,
                visit_signature(syn::Signature) Signature signature left_signature,
                visit_type_tuple(syn::TypeTuple) Tuple tuple left_tuple,
                visit_type_path(syn::TypePath) TypePath type_path left_type_path,
                visit_expr_method_call(syn::ExprMethodCall) MethodCall method_call left_method_call,
                visit_vis_restricted(syn::VisRestricted) Restricted restricted left_restricted,
            ]
            barrier [
                visit_block(syn::Block) Block block left_block,
            ]
            gated [
                visit_item_mod(syn::ItemMod) Module module left_module,
            ]
        }
    };
}

macro_rules! hooks {
    (
        hooks [$($hook:ident($view:ident) $left:ident),* $(,)?]
        nodes $nodes:tt
        barrier $barrier:tt
        gated $gated:tt
    ) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Node {
            $($view,)*
            Macro,
        }

        impl Node {
            const fn same(self, other: Node) -> Option<Node> {
                match (self, other) {
                    $((Node::$view, Node::$view) => Some(other),)*
                    (Node::Macro, Node::Macro) => Some(other),
                    _other => None,
                }
            }
        }

        pub(crate) trait Hooks {
            const READS: Nodes;

            $(
                fn $hook(&mut self, _: $view<'_>) -> Descent {
                    Descent::Into
                }

                fn $left(&mut self, _: $view<'_>) {}
            )*

            fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
                Expanded::INHERITED
            }

            fn walked(&mut self, node: impl Walkable)
            where
                Self: Sized,
            {
                node.walked_by(&mut Nested(self));
            }
        }
    };
}

macro_rules! nested {
    (
        hooks $hooks:tt
        nodes [$($visit:ident($node:ty) $read:ident $hook:ident $left:ident),* $(,)?]
        barrier [$($barred:ident($barred_node:ty) $barred_read:ident $barred_hook:ident $barred_left:ident),* $(,)?]
        gated [
            $($gated_visit:ident($gated_node:ty) $gated_read:ident $gated_hook:ident $gated_left:ident),* $(,)?
        ]
    ) => {
        impl<'ast, Walked: Hooks> Visit<'ast> for Nested<'_, Walked> {
            $(
                fn $visit(&mut self, node: &'ast $node) {
                    let into = Some(Hooks::$hook(self.0, node.into())).filter(|descent| *descent == Descent::Into);
                    into.map_or_default(|_into| visit::$visit(self, node));
                    Hooks::$left(self.0, node.into());
                }
            )*

            $(
                fn $barred(&mut self, node: &'ast $barred_node) {
                    let entered = Hooks::$barred_hook(self.0, node.into());
                    let into = Some(entered).filter(|descent| *descent == Descent::Into);
                    into.map_or_default(|_into| visit::$barred(self, node));
                    Hooks::$barred_left(self.0, node.into());
                }
            )*

            $(
                fn $gated_visit(&mut self, node: &'ast $gated_node) {
                    let into = Some(Hooks::$gated_hook(self.0, node.into())).filter(|descent| *descent == Descent::Into);
                    into.map_or_default(|_into| visit::$gated_visit(self, node));
                    Hooks::$gated_left(self.0, node.into());
                }
            )*

            fn visit_macro(&mut self, node: &'ast syn::Macro) {
                Hooks::macro_called(self.0, node.into());
                visit::visit_macro(self, node);
            }
        }
    };
}

#[derive(Debug)]
struct Nested<'hooks, Walked>(&'hooks mut Walked);

macro_rules! reads {
    (impl Hooks for $lint:ty { $($written:tt)* }) => {
        crate::hooks::reads!(@read [$lint] [] [] $($written)*);
    };
    (@read [$lint:ty] [$($read:ident)*] [$($hooks:tt)*]
        fn $hook:ident(&mut $me:tt, $taken:tt: $view:ident<$life:lifetime>)
        $(-> $told:ty)? $body:block $($rest:tt)*) => {
        crate::hooks::reads!(
            @read [$lint] [$($read)* $view]
            [$($hooks)* fn $hook(&mut $me, $taken: $view<$life>) $(-> $told)? $body]
            $($rest)*
        );
    };
    (@read [$lint:ty] [$($read:ident)*] [$($hooks:tt)*]
        fn $hook:ident(&mut $me:tt, $taken:tt: crate::model::$view:ident<$life:lifetime>)
        $(-> $told:ty)? $body:block $($rest:tt)*) => {
        crate::hooks::reads!(
            @read [$lint] [$($read)* $view]
            [$($hooks)* fn $hook(&mut $me, $taken: crate::model::$view<$life>) $(-> $told)? $body]
            $($rest)*
        );
    };
    (@read [$lint:ty] [$($read:ident)*] [$($hooks:tt)*]) => {
        impl crate::hooks::Hooks for $lint {
            const READS: crate::hooks::Nodes = crate::hooks::Nodes::of(&[$(crate::hooks::Node::$read,)*]);

            $($hooks)*
        }
    };
}

nodes!(hooks {});

nodes!(nested {});

pub(crate) use {nodes, reads};
