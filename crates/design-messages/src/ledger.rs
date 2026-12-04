use store_ports::Prepared;
use transcript_ports::{
    Body, Call, Instant, MessageId, ModelName, Opening, SessionId, Spend, Step, Tokens, Tool, ToolName, ToolUseId,
    Trigger, Uuid, WorkingDirectory,
};

#[derive(Debug)]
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

#[derive(Debug)]
pub(crate) struct ToolRow {
    id: ToolUseId,
    message: MessageId,
    name: ToolName,
    target: Option<Body>,
}

#[derive(Debug)]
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
                tools: call.tools().iter().map(|tool| ToolRow::of(call.message(), tool)).collect(),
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
        let calls = self.calls.iter().map(CallRow::upserted);
        let tools = self.tools.iter().map(ToolRow::inserted);
        calls.chain(tools).chain(self.openings.iter().map(OpeningRow::inserted))
    }
}

impl From<&Call> for CallRow {
    fn from(call: &Call) -> CallRow {
        let usage = call.usage();
        CallRow {
            message: call.message().clone(),
            session: call.session().clone(),
            at: call.at().clone(),
            model: call.model().clone(),
            fresh: usage.spent(Spend::Fresh),
            written: usage.spent(Spend::Written),
            read: usage.spent(Spend::Read),
            output: usage.spent(Spend::Output),
            place: call.place().cloned(),
        }
    }
}

impl CallRow {
    fn upserted(&self) -> Prepared<()> {
        let CallRow { message, session, at, model, fresh, written, read, output, place } = self;
        store_ports::query!(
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
"#,
            message: MessageId,
            session: SessionId,
            at: Instant,
            model: ModelName,
            fresh: Tokens,
            written: Tokens,
            read: Tokens,
            output: Tokens,
            place: Option<WorkingDirectory>
        )
    }
}

impl ToolRow {
    fn of(message: &MessageId, tool: &Tool) -> ToolRow {
        ToolRow {
            id: tool.id().clone(),
            message: message.clone(),
            name: tool.name().clone(),
            target: tool.target().cloned(),
        }
    }

    fn inserted(&self) -> Prepared<()> {
        let ToolRow { id, message, name, target } = self;
        store_ports::query!(
            r#"
INSERT
  OR IGNORE INTO tool_uses (id, message, name, target)
VALUES
  (?1, ?2, ?3, ?4)
"#,
            id: ToolUseId,
            message: MessageId,
            name: ToolName,
            target: Option<Body>
        )
    }
}

impl From<&Opening> for OpeningRow {
    fn from(opening: &Opening) -> OpeningRow {
        OpeningRow {
            uuid: opening.uuid().clone(),
            session: opening.session().clone(),
            at: opening.at().clone(),
            trigger: opening.trigger(),
        }
    }
}

impl OpeningRow {
    fn inserted(&self) -> Prepared<()> {
        let OpeningRow { uuid, session, at, trigger } = self;
        store_ports::query!(
            r#"
INSERT
  OR IGNORE INTO openings (uuid, session, at, trigger)
VALUES
  (?1, ?2, ?3, ?4)
"#,
            uuid: Uuid,
            session: SessionId,
            at: Instant,
            trigger: Trigger
        )
    }
}
