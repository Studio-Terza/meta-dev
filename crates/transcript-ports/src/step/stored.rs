use store_derive::Statement;
use store_ports::{Prepared, Statement, Written};

use super::{Call, MessageId, ModelName, Opening, Step, Tokens, Tool, ToolName, ToolUseId, Trigger, WorkingDirectory};
use crate::{Body, Instant, SessionId, Uuid};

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
struct CallRow<'call> {
    message: &'call MessageId,
    session: &'call SessionId,
    at: &'call Instant,
    model: &'call ModelName,
    fresh: Tokens,
    written: Tokens,
    read: Tokens,
    output: Tokens,
    place: &'call Option<WorkingDirectory>,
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
struct ToolRow<'call> {
    id: &'call ToolUseId,
    message: &'call MessageId,
    name: &'call ToolName,
    target: &'call Option<Body>,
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
struct OpeningRow<'call> {
    uuid: &'call Uuid,
    session: &'call SessionId,
    at: &'call Instant,
    trigger: Trigger,
}

impl Step {
    pub(crate) fn stored(steps: &[Step], session: &SessionId) -> Vec<Prepared<Written>> {
        let calls = steps.iter().filter_map(|step| match step {
            Step::Called(call) => Some(call.stored(session)),
            Step::Opened(_) => None,
        });
        let tools = steps.iter().flat_map(|step| match step {
            Step::Called(call) => call.tools.iter().map(|tool| tool.stored(&call.message)).collect(),
            Step::Opened(_) => Vec::new(),
        });
        let openings = steps.iter().filter_map(|step| match step {
            Step::Opened(opening) => Some(opening.stored(session)),
            Step::Called(_) => None,
        });
        calls.chain(tools).chain(openings).collect()
    }
}

impl Call {
    fn stored(&self, session: &SessionId) -> Prepared<Written> {
        let row = CallRow {
            message: &self.message,
            session,
            at: &self.at,
            model: &self.model,
            fresh: self.usage.fresh,
            written: self.usage.written,
            read: self.usage.read,
            output: self.usage.output,
            place: &self.place,
        };
        row.prepared()
    }
}

impl Tool {
    fn stored(&self, message: &MessageId) -> Prepared<Written> {
        ToolRow { id: &self.id, message, name: &self.name, target: &self.target }.prepared()
    }
}

impl Opening {
    fn stored(&self, session: &SessionId) -> Prepared<Written> {
        OpeningRow { uuid: &self.uuid, session, at: &self.at, trigger: self.trigger }.prepared()
    }
}
