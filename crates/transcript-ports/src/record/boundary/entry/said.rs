use invariants::Ignoring;
use json_ports::{JsonFailure, Object};

use crate::{Body, Ignored, Line, Unrecognised};

#[derive(Debug)]
pub enum Said {
    Text(Body),
    Silent,
    Unrecognised(Unrecognised),
}

#[derive(Debug)]
pub enum Block<Kind> {
    Known(Kind),
    Unknown(Unrecognised),
}

pub trait Recognised: Sized {
    fn recognised(object: Object<'_>) -> Option<Self>;
}

pub trait Spoken: Recognised {
    fn said(self) -> Said;
}

impl<Kind: Recognised> Block<Kind> {
    pub(crate) fn read(object: Object<'_>) -> Result<Block<Kind>, JsonFailure> {
        Kind::recognised(object).map_or_else(|| object.whole().map(Block::Unknown), |known| Ok(Block::Known(known)))
    }
}

impl<Kind: Spoken> From<Block<Kind>> for Said {
    fn from(block: Block<Kind>) -> Said {
        match block {
            Block::Known(known) => known.said(),
            Block::Unknown(unrecognised) => Said::Unrecognised(unrecognised),
        }
    }
}

pub trait Hears {
    fn text(self, text: Body) -> Line;

    fn silence(self) -> Line;

    fn unrecognised(self, unrecognised: Unrecognised) -> Line;
}

impl Said {
    pub fn heard<By: Hears>(self, by: By) -> Line {
        match self {
            Said::Text(text) => by.text(text),
            Said::Silent => by.silence(),
            Said::Unrecognised(unrecognised) => by.unrecognised(unrecognised),
        }
    }

    fn joined(self, next: Said) -> Said {
        match self {
            Said::Text(text) => next.after(text),
            Said::Silent => next,
            Said::Unrecognised(unrecognised) => Said::Unrecognised(unrecognised),
        }
    }

    fn after(self, before: Body) -> Said {
        match self {
            Said::Text(text) => before.joined(&text).ignoring(Ignored::Oversized).map_or(Said::Silent, Said::Text),
            Said::Silent => Said::Text(before),
            Said::Unrecognised(unrecognised) => Said::Unrecognised(unrecognised),
        }
    }
}

impl FromIterator<Said> for Said {
    fn from_iter<Pieces: IntoIterator<Item = Said>>(pieces: Pieces) -> Said {
        pieces.into_iter().fold(Said::Silent, Said::joined)
    }
}
