use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use design_messages::Day;
use file_ports::Location;
use grammar::shell::{Act, Directory, Ran, Reach, Unreadable};
use grammar::{Unread, Whole};
use invariants::Ignoring;
use json_derive::Ours;
use logos::Logos;
use pipeline::Measure;
use port_derive::Op;
use store_derive::{Columns, Statement};
use store_ports::{Fetches, Query, Statement, StoreFailure};
use transcript_ports::{Body, MessageId, ToolName};

use super::value::Worktrees;
use crate::cli::request::ignored::Ignored;

#[derive(Debug, Columns)]
struct ToolSpent {
    message: MessageId,
    name: ToolName,
    target: Option<Body>,
}

#[derive(Debug, Statement)]
#[statement(
    r#"
SELECT
  t.message,
  t.name,
  t.target
FROM
  tool_uses t
  JOIN calls c ON c.message = t.message
WHERE
  date(c.at) = coalesce(?1, date(c.at))
"#,
    Row = ToolSpent
)]
struct ToolsOn<'day> {
    day: &'day Option<Day>,
}

#[derive(Clone, Debug, Op)]
pub struct DayTools(Option<Day>);

#[derive(Debug)]
pub struct Tooled(BTreeMap<MessageId, Vec<ToolSpent>>);

#[derive(Ours, serde::Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Activity {
    Read,
    Write,
    Verify,
    Wait,
    Coordinate,
    Reason,
    Mixed,
    Unclassified(Unknown),
}

#[derive(Ours, serde::Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Unknown {
    Tool(ToolName),
    Program(Ran),
    Unread(Unreadable),
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug)]
enum Tool {
    #[regex("Read|Grep|Glob|WebFetch|WebSearch|ToolSearch|ListAgents|TaskList|TaskGet")]
    Looked,
    #[regex("Edit|Write|MultiEdit|NotebookEdit|Artifact")]
    Wrote,
    #[regex("TaskOutput|ScheduleWakeup|Monitor")]
    Waited,
    #[regex("Agent|Task|SendMessage|CrossSessionMessage|TaskCreate|TaskUpdate|TaskStop|TodoWrite|Skill")]
    #[regex("EnterWorktree|ExitWorktree|CronCreate|CronDelete")]
    Directed,
    #[token("Bash")]
    Shell,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug)]
enum Program {
    #[token("design")]
    Design,
    #[token("gh")]
    Gh,
    #[token("git")]
    Git,
    #[regex("sleep|until|wait")]
    Sleeps,
    #[regex("cargo|make|yarn|npm|npx|docker|lldb|swift|xcodebuild|rustc|tsc")]
    Builds,
    #[regex("cd|echo|printf|pwd|true|false|export|test|\\[|:|bash|sh|zsh|env|time|timeout|xargs|set|exit|break")]
    #[regex("continue|read|shift|return|local|eval|source|\\.")]
    Neutral,
    #[regex("pkill|kill|crontab|rustup|claude|open")]
    Directs,
    #[regex("ls|cat|head|tail|grep|rg|find|wc|sed|awk|sort|uniq|cut|tr|jq|sqlite3|diff|xxd|date|which|du|stat|file")]
    #[regex("tree|readlink|realpath|basename|dirname|od|paste|rev|fold|comm|df|nproc|ps|pgrep|lsof|sysctl|python3")]
    #[regex("perl|node|aws|hex|hq|curl|shasum|md5|column|seq|printenv|whoami|uname|tac|less|nl|strings|dig|cmp")]
    Reads,
    #[regex("mkdir|rm|rmdir|cp|mv|touch|ln|chmod|tee|rustfmt|prettier|tar")]
    Writes,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Served {
    #[regex("mcp__[A-Za-z0-9]+([_-][A-Za-z0-9]+)*__")]
    Server,
    #[regex("[A-Za-z0-9]+", |verb| Whole::of(verb.slice()))]
    Verb(ServedVerb),
    #[regex("[_-][A-Za-z0-9_-]*")]
    Object,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum ServedVerb {
    #[regex("get|list|search|query|read|find|fetch|traceql|extract|export|whoami")]
    Looks,
    #[regex("save|create|update|delete|send|merge|mark|post|share|unshare|upload|publish|submit|resolve")]
    Changes,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug)]
enum GitVerb {
    #[regex("log|show|diff|status|blame|rev-parse|ls-files|ls-remote|grep|branch|merge-base|cat-file|ls-tree")]
    #[regex("rev-list|reflog|merge-tree|check-ignore|archive|config|remote|describe|for-each-ref|shortlog|show-ref")]
    #[regex("symbolic-ref|name-rev|count-objects|range-diff|whatchanged|var")]
    Looks,
    #[regex("add|commit|push|fetch|pull|merge|worktree|checkout|switch|rebase|reset|stash|rm|mv|tag|cherry-pick")]
    #[regex("revert|restore|apply|am|clean|init|clone|gc|prune|update-ref|update-index|notes|bisect")]
    Changes,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug)]
enum GhVerb {
    #[token("run watch")]
    Watches,
    #[regex("api|search|auth status|repo view|(pr|run|issue|workflow|release) (view|list)|run download")]
    #[regex("pr (diff|checks|status)")]
    Looks,
    #[regex("pr (create|merge|edit|close|comment|update-branch|ready|reopen|review)|run (rerun|cancel)|workflow run")]
    #[regex("issue (create|comment|close)|label")]
    Changes,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug)]
enum DesignVerb {
    #[regex("lint|scoped")]
    Lint,
    #[token("wait")]
    Wait,
    #[regex("ledger|version")]
    Ledger,
    #[regex("ingest|reconcile|hook")]
    Drives,
}

impl FromStr for Tool {
    type Err = Unread;

    fn from_str(name: &str) -> Result<Tool, Unread> {
        Whole::of(name).ok_or(Unread)
    }
}

impl FromStr for ServedVerb {
    type Err = Unread;

    fn from_str(name: &str) -> Result<ServedVerb, Unread> {
        let read: Vec<Served> = Whole::lexed(name).ok_or(Unread)?;
        match read.as_slice() {
            [Served::Server, Served::Verb(verb), ..] => Ok(*verb),
            _unserved => Err(Unread),
        }
    }
}

impl From<Option<Day>> for DayTools {
    fn from(day: Option<Day>) -> DayTools {
        DayTools(day)
    }
}

impl Query for DayTools {
    type Rows = Tooled;

    fn rows(self, statements: &mut impl Fetches) -> Result<Tooled, StoreFailure> {
        let rows = statements.rows(ToolsOn { day: &self.0 }.prepared())?;
        let used = rows.into_iter().map(|tool| BTreeMap::from([(tool.message.clone(), vec![tool])]));
        Ok(Tooled(BTreeMap::total(used)))
    }
}

impl Tooled {
    pub fn activity(&self, message: &MessageId) -> Activity {
        Activity::of(self.0.get(message).map_or(&[], Vec::as_slice))
    }

    pub fn located(&self, message: &MessageId, cwd: &Location) -> Option<Location> {
        self.0.get(message)?.iter().find_map(|tool| Activity::located(tool, cwd))
    }
}

impl Activity {
    fn of(tools: &[ToolSpent]) -> Activity {
        let kinds: BTreeSet<Activity> = tools.iter().flat_map(Activity::used).collect();
        let unclassified = kinds.iter().find(|kind| matches!(kind, Activity::Unclassified(_)));
        match (unclassified, kinds.first(), kinds.len()) {
            (Some(unknown), _, _) => unknown.clone(),
            (None, None, _) => Activity::Reason,
            (None, Some(one), 1) => one.clone(),
            (None, Some(_), _) => Activity::Mixed,
        }
    }

    fn used(tool: &ToolSpent) -> Vec<Activity> {
        match tool.name.read() {
            Some(Tool::Looked) => vec![Activity::Read],
            Some(Tool::Wrote) => vec![Activity::Write],
            Some(Tool::Waited) => vec![Activity::Wait],
            Some(Tool::Directed) => vec![Activity::Coordinate],
            Some(Tool::Shell) => Activity::shell(tool.target.as_ref()),
            None => vec![Activity::served(&tool.name)],
        }
    }

    fn served(name: &ToolName) -> Activity {
        match name.read() {
            Some(ServedVerb::Looks) => Activity::Read,
            Some(ServedVerb::Changes) => Activity::Coordinate,
            None => Activity::Unclassified(Unknown::Tool(name.clone())),
        }
    }

    fn located(tool: &ToolSpent, cwd: &Location) -> Option<Location> {
        let target = tool.target.as_ref()?;
        match tool.name.read()? {
            Tool::Looked | Tool::Wrote => Location::from(target).absolute().map(Location::normalized),
            Tool::Shell => {
                let ended = target.directory(Reach::Compound).ignoring(Ignored::Unclassed)?;
                match ended {
                    Directory::Started => None,
                    Directory::Changed(_) | Directory::Unknown => Worktrees::directed(cwd, &ended),
                }
            }
            Tool::Waited | Tool::Directed => None,
        }
    }

    fn shell(command: Option<&Body>) -> Vec<Activity> {
        let acted = command.map_or(Ok(Vec::new()), |said| said.acts(Reach::Compound));
        let classed = |act: &Act| match act {
            Act::Ran(ran) => Activity::ran(ran),
            Act::Unruled(_)
            | Act::Interpreted(_)
            | Act::Edited { .. }
            | Act::Merged(_)
            | Act::Pushed { .. }
            | Act::Branched { .. }
            | Act::Named(_) => None,
        };
        match acted.map(|acts| acts.iter().filter_map(classed).collect::<BTreeSet<_>>()) {
            Err(unreadable) => vec![Activity::Unclassified(Unknown::Unread(unreadable))],
            Ok(kinds) if kinds.iter().all(|kind| *kind == Activity::Read) => vec![Activity::Read],
            Ok(kinds) => kinds.into_iter().filter(|kind| *kind != Activity::Read).collect(),
        }
    }

    fn ran(ran: &Ran) -> Option<Activity> {
        let unknown = || Activity::Unclassified(Unknown::Program(ran.shown()));
        match ran.program::<Program>() {
            Some(Program::Builds) => Some(Activity::Verify),
            Some(Program::Sleeps) => Some(Activity::Wait),
            Some(Program::Neutral) => None,
            Some(Program::Directs) => Some(Activity::Coordinate),
            Some(Program::Reads) => Some(Activity::Read),
            Some(Program::Writes) => Some(Activity::Write),
            Some(Program::Git) => Some(match ran.verb::<GitVerb>() {
                Some(GitVerb::Looks) => Activity::Read,
                Some(GitVerb::Changes) => Activity::Coordinate,
                None => unknown(),
            }),
            Some(Program::Gh) => Some(match ran.verb::<GhVerb>() {
                Some(GhVerb::Watches) => Activity::Wait,
                Some(GhVerb::Looks) => Activity::Read,
                Some(GhVerb::Changes) => Activity::Coordinate,
                None => unknown(),
            }),
            Some(Program::Design) => Some(match ran.verb::<DesignVerb>() {
                Some(DesignVerb::Lint) => Activity::Verify,
                Some(DesignVerb::Wait) => Activity::Wait,
                Some(DesignVerb::Ledger) => Activity::Read,
                Some(DesignVerb::Drives) => Activity::Coordinate,
                None => unknown(),
            }),
            None => Some(Activity::Unclassified(Unknown::Program(ran.unspoken()))),
        }
    }
}
