use pipeline::Measure;
use port_derive::Op;
use store_ports::{Batch, Execute, Statement, StoreFailure, Written};
use transcript_ports::{Authorship, Kind, Line, Read, SessionId};

use crate::boundary::{CursorRow, MessageRow};
use crate::ended::EndedRow;
use crate::ledger::Ledger;

#[derive(Debug, Op)]
pub struct SessionRecords {
    lifted: Lifted,
    ledger: Ledger,
    cursor: CursorRow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Workspace,
    Foreign,
}

pipeline::measured! {
    #[derive(Debug)]
    struct Lifted {
        messages: Vec<MessageRow>,
        ended: Vec<EndedRow>,
        unrecognised: Vec<Kind>,
    }
}

impl SessionRecords {
    #[must_use]
    pub fn read(session: &SessionId, read: &Read, reach: Reach) -> SessionRecords {
        let lifted = match reach {
            Reach::Workspace => Lifted::total(read.lines().iter().map(Lifted::from)),
            Reach::Foreign => Lifted::default(),
        };
        SessionRecords {
            lifted,
            ledger: Ledger::total(read.steps().iter().map(Ledger::from)).filed(session),
            cursor: read.reached(|cursor| CursorRow::reached(session, cursor)),
        }
    }

    pub fn authors(&self) -> impl Iterator<Item = Authorship> + '_ {
        self.lifted.messages.iter().map(|message| message.made(|author| author))
    }

    #[must_use]
    pub fn unrecognised(&self) -> &[Kind] {
        &self.lifted.unrecognised
    }
}

impl From<&Line> for Lifted {
    fn from(line: &Line) -> Lifted {
        match line {
            Line::Said(record) => Lifted { messages: vec![MessageRow::from(record)], ..Lifted::default() },
            Line::Ended(task) => Lifted { ended: vec![EndedRow::new(task.clone())], ..Lifted::default() },
            Line::Unrecognised(unread) => {
                Lifted { unrecognised: unread.made(|kind| vec![kind.clone()]), ..Lifted::default() }
            }
            Line::Fed(_) | Line::Skipped(_) => Lifted::default(),
        }
    }
}

impl Batch for SessionRecords {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        let messages = self.lifted.messages.iter().map(MessageRow::prepared);
        let ended = self.lifted.ended.iter().map(EndedRow::prepared);
        statements.written(messages.chain(ended).chain(self.ledger.inserted()).chain([self.cursor.prepared()]))
    }
}
