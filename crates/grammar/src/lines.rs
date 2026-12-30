use std::str::FromStr;
use std::vec;

use logos::Logos;

use crate::Whole;

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Piece<'text> {
    #[regex("[^\n]*\n", |line| line.slice().get(..line.slice().len() - 1), allow_greedy = true)]
    #[regex("[^\n]+", |line| line.slice(), allow_greedy = true)]
    Line(&'text str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lines<Item>(Vec<Item>);

impl<Item: FromStr> FromStr for Lines<Item> {
    type Err = Item::Err;

    fn from_str(text: &str) -> Result<Lines<Item>, Item::Err> {
        Whole::known(text).into_iter().map(|Piece::Line(line)| line.parse()).collect::<Result<_, _>>().map(Lines)
    }
}

impl<Item> IntoIterator for Lines<Item> {
    type Item = Item;
    type IntoIter = vec::IntoIter<Item>;

    fn into_iter(self) -> vec::IntoIter<Item> {
        self.0.into_iter()
    }
}
