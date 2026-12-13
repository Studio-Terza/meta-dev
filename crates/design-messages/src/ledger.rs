use store_derive::Statement;
use store_ports::{Prepared, Statement};
use transcript_ports::{
    Body, Call, Instant, MessageId, ModelName, Opening, SessionId, Step, Tokens, Tool, ToolName, ToolUseId, Trigger,
    Uuid, WorkingDirectory,
};

#[derive(Debug, Statement)]
#[statement(
    r#"
INSERT INTO
  calls (message, session, at, model, fresh, written, read, output, place)
VALUES
  (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
ON CONFLICT (message) DO UPDATE
SET
  at = max(at, excluded.at),
  output = max(output, excluded.output)
WHERE
  excluded.at > at
  OR excluded.output > output
"#
)]
pub(crate) struct CallRow {
    message: MessageId,
    session: SessionId,
    at: Instant,
    model: ModelName,
    fresh: Tokens,
    written: Tokens,
    read: Tokens,
    output: Tokens,
    place: Option<WorkingDirectory>,
}

#[derive(Debug, Statement)]
#[statement(
    r#"
INSERT
  OR IGNORE INTO tool_uses (id, message, name, target)
VALUES
  (?1, ?2, ?3, ?4)
"#
)]
pub(crate) struct ToolRow {
    id: ToolUseId,
    message: MessageId,
    name: ToolName,
    target: Option<Body>,
}

#[derive(Debug, Statement)]
#[statement(
    r#"
INSERT
  OR IGNORE INTO openings (uuid, session, at, trigger)
VALUES
  (?1, ?2, ?3, ?4)
"#
)]
pub(crate) struct OpeningRow {
    uuid: Uuid,
    session: SessionId,
    at: Instant,
    trigger: Trigger,
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct Ledger {
        calls: Vec<CallRow>,
        tools: Vec<ToolRow>,
        openings: Vec<OpeningRow>,
    }
}

impl From<&Step> for Ledger {
    fn from(step: &Step) -> Ledger {
        match step {
            Step::Opened(opening) => Ledger { openings: vec![OpeningRow::from(opening)], ..Ledger::default() },
            Step::Called(call) => Ledger {
                calls: vec![CallRow::from(call)],
                tools: call.made(|message, _session, _at, _model, _usage, _place| {
                    call.tools().iter().map(|tool| ToolRow::of(message, tool)).collect()
                }),
                ..Ledger::default()
            },
        }
    }
}

impl Ledger {
    pub(crate) fn filed(self, session: &SessionId) -> Ledger {
        let calls = self.calls.into_iter().map(|call| CallRow { session: session.clone(), ..call }).collect();
        let openings =
            self.openings.into_iter().map(|opening| OpeningRow { session: session.clone(), ..opening }).collect();
        Ledger { calls, openings, ..self }
    }

    pub(crate) fn inserted(&self) -> impl Iterator<Item = Prepared<()>> + '_ {
        let calls = self.calls.iter().map(CallRow::prepared);
        let tools = self.tools.iter().map(ToolRow::prepared);
        calls.chain(tools).chain(self.openings.iter().map(OpeningRow::prepared))
    }
}

impl From<&Call> for CallRow {
    fn from(call: &Call) -> CallRow {
        call.made(|message, session, at, model, usage, place| {
            usage.made(|fresh, written, read, output| CallRow {
                message: message.clone(),
                session: session.clone(),
                at: at.clone(),
                model: model.clone(),
                fresh,
                written,
                read,
                output,
                place: place.cloned(),
            })
        })
    }
}

impl ToolRow {
    fn of(message: &MessageId, tool: &Tool) -> ToolRow {
        tool.made(|id, name, target| ToolRow {
            id: id.clone(),
            message: message.clone(),
            name: name.clone(),
            target: target.cloned(),
        })
    }
}

impl From<&Opening> for OpeningRow {
    fn from(opening: &Opening) -> OpeningRow {
        opening.made(|uuid, session, at, trigger| OpeningRow {
            uuid: uuid.clone(),
            session: session.clone(),
            at: at.clone(),
            trigger,
        })
    }
}
