use std::fmt;
use std::str::FromStr;

use grammar::Whole;
use json_derive::Foreign;
use logos::Logos;
use newtype_derive::{Display, Newtype, Parsed};

#[derive(Foreign, Parsed, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Repository {
    owner: Owner,
    name: Named,
}

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Owner(String);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Named(String);

#[derive(Debug, thiserror::Error)]
#[error("a repository is an owner of letters, digits, '-' or '_', a '/', and a name that may hold '.' too")]
pub struct Unowned;

#[derive(Logos, json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
enum Piece {
    #[token("https://github.com/")]
    #[token("git@github.com:")]
    Host,
    #[regex("[A-Za-z0-9_-]+/", |piece| piece.slice().get(..piece.slice().len() - 1).map(|owner| Owner(owner.to_owned())))]
    Owner(Owner),
    #[regex("[A-Za-z0-9._-]+", |piece| Named(piece.slice().to_owned()))]
    #[regex("[A-Za-z0-9._-]+\\.git", |piece| piece.slice().get(..piece.slice().len() - 4).map(|name| Named(name.to_owned())), priority = 100)]
    Name(Named),
    #[token("\n")]
    Printed,
}

impl FromStr for Repository {
    type Err = Unowned;

    fn from_str(text: &str) -> Result<Repository, Unowned> {
        let pieces: Vec<Piece> = Whole::lexed(text).ok_or(Unowned)?;
        match pieces.as_slice() {
            [Piece::Owner(owner), Piece::Name(name)]
            | [Piece::Host, Piece::Owner(owner), Piece::Name(name)]
            | [Piece::Host, Piece::Owner(owner), Piece::Name(name), Piece::Printed] => {
                Ok(Repository { owner: owner.clone(), name: name.clone() })
            }
            _unowned => Err(Unowned),
        }
    }
}

impl fmt::Display for Repository {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}/{}", self.owner, self.name)
    }
}
