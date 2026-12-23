use std::{iter, mem};

use file_ports::{Files, Location, Text};
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Data, DeriveInput, Error, Fields as Bodied, GenericParam, Generics, LifetimeParam, Member, parse_quote};

use crate::marks::{Marker, Marks, Worded};
use crate::named::Named;
use crate::refused::Refused;
use crate::typed::Typed;
use crate::written::Written;

#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub name: Named,
    pub own: Written,
    pub visible: Written,
    pub marks: Marks,
    pub generic: Generic,
    pub shape: Shape,
}

#[derive(Clone, Debug)]
pub(crate) struct Generic(Generics);

#[derive(Clone, Debug)]
pub(crate) enum Shape {
    Struct(Fields),
    Enum(Vec<Branch>),
    Union(Fields),
}

#[derive(Clone, Debug)]
pub(crate) struct Branch {
    pub name: Named,
    pub marks: Marks,
    pub fields: Fields,
}

#[derive(Clone, Debug)]
pub(crate) enum Fields {
    Named(Vec<Field>),
    Unnamed(Vec<Field>),
}

#[derive(Clone, Debug)]
pub(crate) struct Field {
    pub name: Named,
    pub visible: Written,
    pub marks: Marks,
    pub held: Typed,
}

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("the type names the file it is written in: #[{0}(\"file\")]")]
    Unmarked(Marker),
}

impl Item {
    pub(crate) fn filed(&self, marker: Marker, files: &impl Files, base: &Location) -> Result<Written, Refused> {
        let named: Vec<Worded> = self.marks.read(marker)?;
        let relative = named.first().ok_or_else(|| Refused::at(&self.name, Refusal::Unmarked(marker)))?;
        let text = files.read_text(&base.join(&Text::from(relative)));
        text.map(|read| Written::from(read.as_ref().to_token_stream())).map_err(|unread| Refused::at(relative, unread))
    }
}

impl Generic {
    pub(crate) fn implemented(&self, what: &impl ToTokens, body: &impl ToTokens) -> Written {
        let (parameters, _, bounds) = self.0.split_for_impl();
        quote!(impl #parameters #what #bounds { #body }).into()
    }

    pub(crate) fn bounded(self, required: impl IntoIterator<Item = Written>) -> Generic {
        let mut generics = self.0;
        let predicates = &mut generics.make_where_clause().predicates;
        let bounds = required.into_iter().map(|bound| parse_quote!(#bound));
        *predicates = mem::take(predicates).into_iter().chain(bounds).collect();
        Generic(generics)
    }

    pub(crate) fn lent(self) -> Generic {
        let Generics { lt_token, params, gt_token, where_clause } = self.0;
        let borrowed = GenericParam::Lifetime(LifetimeParam::new(parse_quote!('newtype)));
        Generic(Generics { lt_token, params: iter::once(borrowed).chain(params).collect(), gt_token, where_clause })
    }
}

impl AsRef<[Field]> for Fields {
    fn as_ref(&self) -> &[Field] {
        match self {
            Fields::Named(fields) | Fields::Unnamed(fields) => fields,
        }
    }
}

impl From<Bodied> for Fields {
    fn from(written: Bodied) -> Fields {
        let named = !matches!(written, Bodied::Unnamed(_));
        let fields = written.into_iter().enumerate().map(|(at, field)| Field {
            name: Named::from(field.ident.map_or_else(|| Member::from(at), Member::Named)),
            visible: field.vis.into_token_stream().into(),
            marks: Marks::from(field.attrs),
            held: Typed::from(field.ty),
        });
        if named { Fields::Named(fields.collect()) } else { Fields::Unnamed(fields.collect()) }
    }
}

impl From<Data> for Shape {
    fn from(written: Data) -> Shape {
        match written {
            Data::Struct(shape) => Shape::Struct(Fields::from(shape.fields)),
            Data::Union(shape) => Shape::Union(Fields::from(Bodied::Named(shape.fields))),
            Data::Enum(shape) => {
                let branches = shape.variants.into_iter().map(|variant| Branch {
                    name: Named::from(variant.ident),
                    marks: Marks::from(variant.attrs),
                    fields: Fields::from(variant.fields),
                });
                Shape::Enum(branches.collect())
            }
        }
    }
}

impl Parse for Item {
    fn parse(input: ParseStream<'_>) -> Result<Item, Error> {
        let DeriveInput { attrs, vis, ident, generics, data } = input.parse()?;
        let (_, arguments, _) = generics.split_for_impl();
        Ok(Item {
            own: quote!(#ident #arguments).into(),
            name: Named::from(ident),
            visible: vis.into_token_stream().into(),
            marks: Marks::from(attrs),
            generic: Generic(generics),
            shape: Shape::from(data),
        })
    }
}
