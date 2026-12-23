use invariants::Ignoring;
use proc_macro2::{Group, Spacing, TokenStream, TokenTree};
use syn::parse::discouraged::Speculative;
use syn::parse::{Parse, ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::visit::Visit;
use syn::{Attribute as RawAttribute, Block, Error, Expr, Macro, Stmt, Token, parse2};

use crate::finding::Line;
use crate::ignored::Ignored;
use crate::known::Known;
use crate::model::Attribute;
use crate::named::Named;
use crate::spelling::{Rooting, Spelling};

#[derive(Debug)]
pub(crate) struct Expansion(Vec<Stmt>);

#[derive(Debug)]
struct Unvaried(TokenStream);

#[derive(Debug)]
struct Streams(Vec<TokenStream>);

#[derive(Debug)]
struct Absolutes(Vec<Vec<Named>>);

#[derive(Debug)]
pub(crate) struct Quoted {
    pub line: Line,
    pub called: Option<Known>,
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
        let parsed = bodies.into_iter().filter_map(|body| parse2::<Expansion>(body).ignoring(Ignored::Unparsed));
        Expansion(parsed.flat_map(|expansion| expansion.0).collect())
    }
}

impl Parse for Expansion {
    fn parse(input: ParseStream) -> Result<Expansion, Error> {
        let attempt = input.fork();
        Block::parse_within(&attempt).ignoring(Ignored::Unparsed).map_or_else(
            || {
                let arguments = Punctuated::<Expr, Token![,]>::parse_terminated(input)?;
                Ok(Expansion(arguments.into_iter().map(|argument| Stmt::Expr(argument, None)).collect()))
            },
            |statements| {
                input.advance_to(&attempt);
                Ok(Expansion(statements))
            },
        )
    }
}

impl Expansion {
    pub(crate) fn walk<Visitor: for<'ast> Visit<'ast>>(&self, visitor: &mut Visitor) {
        let _walked: usize = self.0.iter().map(|statement| visitor.visit_stmt(statement)).count();
    }
}

impl From<TokenStream> for Unvaried {
    fn from(body: TokenStream) -> Unvaried {
        let trees: Vec<TokenTree> = body.into_iter().collect();
        let marked = |at: usize, marks: &[char]| match trees.get(at) {
            Some(TokenTree::Punct(mark)) => marks.contains(&mark.as_char()),
            Some(TokenTree::Group(_) | TokenTree::Ident(_) | TokenTree::Literal(_)) | None => false,
        };
        let repeated = |at: usize| {
            let grouped = matches!(trees.get(at), Some(TokenTree::Group(_)));
            grouped && at.checked_sub(1).is_some_and(|before| marked(before, &['$']))
        };
        let ending = |at: usize| marked(at, &['*', '+', '?']);
        let trailing = |at: usize| match (at.checked_sub(1), at.checked_sub(2)) {
            (Some(one), _) if repeated(one) => ending(at) || ending(at + 1),
            (Some(one), Some(two)) if repeated(two) => ending(at) && !ending(one),
            _ => false,
        };
        let kept = trees.iter().enumerate().filter(|(at, _tree)| !marked(*at, &['$']) && !trailing(*at));
        let written = kept.flat_map(|(at, tree)| match tree {
            TokenTree::Group(group) => {
                let inner = Unvaried::from(group.stream()).0;
                let spliced = if repeated(at) {
                    inner
                } else {
                    TokenStream::from(TokenTree::from(Group::new(group.delimiter(), inner)))
                };
                spliced.into_iter().collect::<Vec<TokenTree>>()
            }
            TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => vec![tree.clone()],
        });
        Unvaried(written.collect())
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
                TokenTree::Ident(word) => Some(Named::from(word)),
                TokenTree::Group(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => None,
            });
            names.collect()
        });
        Absolutes(named.collect())
    }
}

impl From<&Macro> for Quoted {
    fn from(invocation: &Macro) -> Quoted {
        let line = Line::from(invocation.bang_token.span);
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
        Quoted {
            line,
            called: invocation.path.get_ident().map(Named::from).and_then(|named| named.known()),
            absolutes: absolutes.concat(),
            attributes: attributes.into_iter().flatten().collect(),
        }
    }
}
