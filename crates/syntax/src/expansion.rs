use claims::{Known, Named};
use invariants::Ignoring;
use number_ports::Count;
use proc_macro2::{Group, Spacing, TokenStream, TokenTree};
use syn::parse::discouraged::Speculative;
use syn::parse::{Nothing, Parse, ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::token::Paren;
use syn::visit::Visit;
use syn::{Attribute as RawAttribute, Block, Error, Expr, Item, Macro, Stmt, Token, parse2};

use crate::ignored::Ignored;
use crate::lined::Lined;
use crate::model::Attribute;
use crate::spelling::{Rooting, Spelling};

#[derive(Default, Debug)]
pub(crate) struct Expansion(Vec<Stmt>);

#[derive(Debug)]
struct Piece(Vec<Stmt>);

#[derive(Default, Debug)]
struct Unvaried(TokenStream);

#[derive(Debug)]
struct Cut(TokenStream);

#[derive(Debug)]
struct Repeating;

#[derive(Debug)]
struct Streams(Vec<TokenStream>);

#[derive(Debug)]
struct Absolutes(Vec<Vec<Named>>);

#[derive(Debug)]
pub(crate) struct Quoted {
    pub absolutes: Vec<Spelling>,
    pub attributes: Vec<Attribute>,
}

impl From<&Macro> for Expansion {
    fn from(invocation: &Macro) -> Expansion {
        let defining = Spelling::from(&invocation.path).last().and_then(Named::known) == Some(Known::MacroRules);
        let bodies = if defining {
            let groups = invocation.tokens.clone().into_iter().filter_map(|tree| match tree {
                TokenTree::Group(group) => Some(group.stream()),
                TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => None,
            });
            groups.skip(1).step_by(2).map(|transcribed| Unvaried::from(transcribed).0).collect()
        } else {
            vec![invocation.tokens.clone()]
        };
        Expansion(bodies.into_iter().flat_map(|body| Expansion::from(body).0).collect())
    }
}

impl From<TokenStream> for Expansion {
    fn from(body: TokenStream) -> Expansion {
        parse2::<Expansion>(body).ignoring(Ignored::Unparsed).unwrap_or_default()
    }
}

impl Parse for Expansion {
    fn parse(input: ParseStream) -> Result<Expansion, Error> {
        let attempt = input.fork();
        Block::parse_within(&attempt).ignoring(Ignored::Unparsed).map_or_else(
            || {
                let pieces = Punctuated::<Piece, Nothing>::parse_terminated(input)?;
                Ok(Expansion(pieces.into_iter().flat_map(|piece| piece.0).collect()))
            },
            |statements| {
                input.advance_to(&attempt);
                Ok(Expansion(statements))
            },
        )
    }
}

impl Parse for Piece {
    fn parse(input: ParseStream) -> Result<Piece, Error> {
        let wearing = input.fork();
        let worn = wearing.call(RawAttribute::parse_outer).ignoring(Ignored::Unparsed);
        let speaking = input.fork();
        match (worn.unwrap_or_default().as_slice(), speaking.parse::<Expr>().ignoring(Ignored::Unparsed)) {
            ([], None) => Ok(match input.parse::<TokenTree>()? {
                TokenTree::Group(group) => Piece(Expansion::from(group.stream()).0),
                TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => Piece(Vec::new()),
            }),
            ([_, ..], None) => {
                input.advance_to(&wearing);
                Ok(Piece(Vec::new()))
            }
            (_, Some(spoken)) => {
                input.advance_to(&speaking);
                Ok(Piece::from(spoken))
            }
        }
    }
}

impl From<Expr> for Piece {
    fn from(spoken: Expr) -> Piece {
        let within = match spoken {
            Expr::Assign(paired) => vec![Stmt::Expr(*paired.left, None), Stmt::Expr(*paired.right, None)],
            Expr::Block(group) => group.block.stmts,
            alone => vec![Stmt::Expr(alone, None)],
        };
        let read = within.into_iter().flat_map(|statement| match statement {
            Stmt::Item(Item::Fn(member)) => member.block.stmts,
            other => vec![other],
        });
        Piece(read.collect())
    }
}

impl Expansion {
    pub(crate) fn walk<Visitor: for<'ast> Visit<'ast>>(&self, visitor: &mut Visitor) {
        let _walked: Count = Count::of(self.0.iter().map(|statement| visitor.visit_stmt(statement)));
    }
}

impl From<TokenStream> for Unvaried {
    fn from(body: TokenStream) -> Unvaried {
        parse2::<Unvaried>(body).ignoring(Ignored::Unparsed).unwrap_or_default()
    }
}

impl Parse for Unvaried {
    fn parse(input: ParseStream) -> Result<Unvaried, Error> {
        let cuts = Punctuated::<Cut, Nothing>::parse_terminated(input)?;
        Ok(Unvaried(cuts.into_iter().flat_map(|cut| cut.0).collect()))
    }
}

impl Parse for Cut {
    fn parse(input: ParseStream) -> Result<Cut, Error> {
        match input.parse::<Option<Token![$]>>()? {
            Some(_marked) if input.peek(Paren) => {
                let repeated: Group = input.parse()?;
                let _repeating: Repeating = input.parse()?;
                Ok(Cut(Unvaried::from(repeated.stream()).0))
            }
            Some(_marked) => Ok(Cut(TokenStream::new())),
            None => Ok(Cut(match input.parse::<TokenTree>()? {
                TokenTree::Group(group) => {
                    TokenTree::from(Group::new(group.delimiter(), Unvaried::from(group.stream()).0)).into()
                }
                alone => alone.into(),
            })),
        }
    }
}

impl Parse for Repeating {
    fn parse(input: ParseStream) -> Result<Repeating, Error> {
        match input.parse::<TokenTree>()? {
            TokenTree::Punct(mark) if matches!(mark.as_char(), '*' | '+' | '?') => Ok(Repeating),
            _separator => input.parse::<TokenTree>().map(|_mark| Repeating),
        }
    }
}

impl From<TokenStream> for Streams {
    fn from(root: TokenStream) -> Streams {
        let nested = root.clone().into_iter().flat_map(|tree| match tree {
            TokenTree::Group(group) => Streams::from(group.stream()).0,
            TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => Vec::new(),
        });
        Streams([root].into_iter().chain(nested.collect::<Vec<TokenStream>>()).collect())
    }
}

impl From<&[TokenTree]> for Absolutes {
    fn from(trees: &[TokenTree]) -> Absolutes {
        let joined = |one: &TokenTree, two: &TokenTree| match (one, two) {
            (TokenTree::Ident(word), TokenTree::Punct(mark)) => {
                mark.as_char() == ':' && word.span().end() == mark.span().start()
            }
            (TokenTree::Punct(mark), TokenTree::Punct(after)) => {
                mark.as_char() == ':' && after.as_char() == ':' && mark.spacing() == Spacing::Joint
            }
            (TokenTree::Punct(mark), TokenTree::Ident(_)) => mark.as_char() == ':',
            _ => false,
        };
        let rooted = trees.chunk_by(joined).filter(|written| {
            matches!(written, [TokenTree::Punct(_), TokenTree::Punct(_), TokenTree::Ident(_), _, _, _, ..])
        });
        let named = rooted.map(|written| {
            let names = written.iter().filter_map(|tree| match tree {
                TokenTree::Ident(word) => Some(Named::told(word)),
                TokenTree::Group(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => None,
            });
            names.collect()
        });
        Absolutes(named.collect())
    }
}

impl From<&Macro> for Quoted {
    fn from(invocation: &Macro) -> Quoted {
        let line = invocation.bang_token.line();
        let levels = Streams::from(invocation.tokens.clone()).0.into_iter();
        let read = levels.map(|level| {
            let trees: Vec<TokenTree> = level.into_iter().collect();
            let named = Absolutes::from(trees.as_slice()).0.into_iter();
            let absolutes = named.map(|names| Spelling { names, rooting: Rooting::Global, line });
            let attributes = trees.array_windows::<2>().filter_map(|pair| {
                let tokens: TokenStream = pair.iter().cloned().collect();
                RawAttribute::parse_outer.parse2(tokens).ignoring(Ignored::Unparsed)
            });
            let worn = attributes.flatten().map(|each| Attribute::from(&each));
            (absolutes.collect::<Vec<Spelling>>(), worn.collect::<Vec<Attribute>>())
        });
        let (absolutes, attributes): (Vec<Vec<Spelling>>, Vec<Vec<Attribute>>) = read.unzip();
        Quoted { absolutes: absolutes.concat(), attributes: attributes.into_iter().flatten().collect() }
    }
}
