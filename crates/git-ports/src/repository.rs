use std::fmt;
use std::str::FromStr;

use grammar::lines::Lines;
use grammar::{Grammar, Whole};
use json_derive::Foreign;
use logos::Logos;
use newtype_derive::{Display, Newtype};

#[derive(Foreign, serde::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(try_from = "String")]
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

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Piece {
    #[token("https://github.com/")]
    #[token("git@github.com:")]
    Host,
    #[regex("[A-Za-z0-9_-]+/", |piece| piece.slice().get(..piece.slice().len() - 1).map(|owner| Owner(owner.to_owned())))]
    Owner(Owner),
    #[regex("[A-Za-z0-9._-]+", |piece| Named(piece.slice().to_owned()))]
    #[regex("[A-Za-z0-9._-]+\\.git", |piece| piece.slice().get(..piece.slice().len() - 4).map(|name| Named(name.to_owned())), priority = 100)]
    Name(Named),
}

impl Repository {
    #[must_use]
    pub fn owned(&self) -> String {
        format!("owner={}", self.owner)
    }

    #[must_use]
    pub fn named(&self) -> String {
        format!("name={}", self.name)
    }
}

impl Grammar for Repository {
    type Unread = Unowned;

    fn parsed(printed: &str) -> Result<Repository, Unowned> {
        let url = Lines::from(printed).into_iter().next().ok_or(Unowned)?;
        match Whole::exactly(&url) {
            Some([Piece::Host, Piece::Owner(owner), Piece::Name(name)]) => Ok(Repository { owner, name }),
            Some([Piece::Host | Piece::Owner(_) | Piece::Name(_), _, _]) | None => Err(Unowned),
        }
    }
}

impl TryFrom<String> for Repository {
    type Error = Unowned;

    fn try_from(text: String) -> Result<Repository, Unowned> {
        text.parse()
    }
}

impl FromStr for Repository {
    type Err = Unowned;

    fn from_str(text: &str) -> Result<Repository, Unowned> {
        match Whole::exactly(text) {
            Some([Piece::Owner(owner), Piece::Name(name)]) => Ok(Repository { owner, name }),
            Some([Piece::Host | Piece::Owner(_) | Piece::Name(_), _]) | None => Err(Unowned),
        }
    }
}

impl fmt::Display for Repository {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}/{}", self.owner, self.name)
    }
}
