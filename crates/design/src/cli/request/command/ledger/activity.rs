use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use design_messages::Day;
use file_ports::Location;
use grammar::shell::{Act, Directory, Ran, Reach};
use grammar::{Grammar, Unread, Whole};
use invariants::Ignoring;
use json_derive::{Foreign, Ours};
use logos::Logos;
use newtype::Wrapping;
use newtype_derive::{Newtype, Serialize};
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
    Program(Spoken),
    Unread(Spoken),
}

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Spoken(String);

#[derive(strum::EnumString, Clone, Copy, Debug)]
enum Tool {
    #[strum(
        serialize = "Read",
        serialize = "Grep",
        serialize = "Glob",
        serialize = "WebFetch",
        serialize = "WebSearch",
        serialize = "ToolSearch",
        serialize = "ListAgents",
        serialize = "TaskList",
        serialize = "TaskGet"
    )]
    Looked,
    #[strum(
        serialize = "Edit",
        serialize = "Write",
        serialize = "MultiEdit",
        serialize = "NotebookEdit",
        serialize = "Artifact"
    )]
    Wrote,
    #[strum(serialize = "TaskOutput", serialize = "ScheduleWakeup", serialize = "Monitor")]
    Waited,
    #[strum(
        serialize = "Agent",
        serialize = "Task",
        serialize = "SendMessage",
        serialize = "CrossSessionMessage",
        serialize = "TaskCreate",
        serialize = "TaskUpdate",
        serialize = "TaskStop",
        serialize = "TodoWrite",
        serialize = "Skill",
        serialize = "EnterWorktree",
        serialize = "ExitWorktree",
        serialize = "CronCreate",
        serialize = "CronDelete"
    )]
    Directed,
    #[strum(serialize = "Bash")]
    Shell,
}

#[derive(strum::EnumString, Clone, Copy, Debug)]
#[strum(serialize_all = "lowercase")]
enum Program {
    Design,
    Gh,
    Git,
    #[strum(serialize = "sleep", serialize = "until", serialize = "wait")]
    Sleeps,
    #[strum(
        serialize = "cargo",
        serialize = "make",
        serialize = "yarn",
        serialize = "npm",
        serialize = "npx",
        serialize = "docker",
        serialize = "lldb",
        serialize = "swift",
        serialize = "xcodebuild",
        serialize = "rustc",
        serialize = "tsc"
    )]
    Builds,
    #[strum(
        serialize = "cd",
        serialize = "echo",
        serialize = "printf",
        serialize = "pwd",
        serialize = "true",
        serialize = "false",
        serialize = "export",
        serialize = "test",
        serialize = "[",
        serialize = ":",
        serialize = "bash",
        serialize = "sh",
        serialize = "zsh",
        serialize = "env",
        serialize = "time",
        serialize = "timeout",
        serialize = "xargs",
        serialize = "set",
        serialize = "exit",
        serialize = "break",
        serialize = "continue",
        serialize = "read",
        serialize = "shift",
        serialize = "return",
        serialize = "local",
        serialize = "eval",
        serialize = "source",
        serialize = "."
    )]
    Neutral,
    #[strum(
        serialize = "pkill",
        serialize = "kill",
        serialize = "crontab",
        serialize = "rustup",
        serialize = "claude",
        serialize = "open"
    )]
    Directs,
    #[strum(
        serialize = "ls",
        serialize = "cat",
        serialize = "head",
        serialize = "tail",
        serialize = "grep",
        serialize = "rg",
        serialize = "find",
        serialize = "wc",
        serialize = "sed",
        serialize = "awk",
        serialize = "sort",
        serialize = "uniq",
        serialize = "cut",
        serialize = "tr",
        serialize = "jq",
        serialize = "sqlite3",
        serialize = "diff",
        serialize = "xxd",
        serialize = "date",
        serialize = "which",
        serialize = "du",
        serialize = "stat",
        serialize = "file",
        serialize = "tree",
        serialize = "readlink",
        serialize = "realpath",
        serialize = "basename",
        serialize = "dirname",
        serialize = "od",
        serialize = "paste",
        serialize = "rev",
        serialize = "fold",
        serialize = "comm",
        serialize = "df",
        serialize = "nproc",
        serialize = "ps",
        serialize = "pgrep",
        serialize = "lsof",
        serialize = "sysctl",
        serialize = "python3",
        serialize = "perl",
        serialize = "node",
        serialize = "aws",
        serialize = "hex",
        serialize = "hq",
        serialize = "curl",
        serialize = "shasum",
        serialize = "md5",
        serialize = "column",
        serialize = "seq",
        serialize = "printenv",
        serialize = "whoami",
        serialize = "uname",
        serialize = "tac",
        serialize = "less",
        serialize = "nl",
        serialize = "strings",
        serialize = "dig",
        serialize = "cmp"
    )]
    Reads,
    #[strum(
        serialize = "mkdir",
        serialize = "rm",
        serialize = "rmdir",
        serialize = "cp",
        serialize = "mv",
        serialize = "touch",
        serialize = "ln",
        serialize = "chmod",
        serialize = "tee",
        serialize = "rustfmt",
        serialize = "prettier",
        serialize = "tar"
    )]
    Writes,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Served {
    #[regex("mcp__[A-Za-z0-9]+([_-][A-Za-z0-9]+)*__")]
    Server,
    #[regex("[A-Za-z0-9]+", |verb| Whole::spelled(verb.slice()))]
    Verb(ServedVerb),
    #[regex("[_-][A-Za-z0-9_-]*")]
    Object,
}

#[derive(strum::EnumString, Foreign, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
enum ServedVerb {
    #[strum(
        serialize = "get",
        serialize = "list",
        serialize = "search",
        serialize = "query",
        serialize = "read",
        serialize = "find",
        serialize = "fetch",
        serialize = "traceql",
        serialize = "extract",
        serialize = "export",
        serialize = "whoami"
    )]
    Looks,
    #[strum(
        serialize = "save",
        serialize = "create",
        serialize = "update",
        serialize = "delete",
        serialize = "send",
        serialize = "merge",
        serialize = "mark",
        serialize = "post",
        serialize = "share",
        serialize = "unshare",
        serialize = "upload",
        serialize = "publish",
        serialize = "submit",
        serialize = "resolve"
    )]
    Changes,
}

#[derive(strum::EnumString, Clone, Copy, Debug)]
#[strum(serialize_all = "kebab-case")]
enum GitVerb {
    #[strum(
        serialize = "log",
        serialize = "show",
        serialize = "diff",
        serialize = "status",
        serialize = "blame",
        serialize = "rev-parse",
        serialize = "ls-files",
        serialize = "ls-remote",
        serialize = "grep",
        serialize = "branch",
        serialize = "merge-base",
        serialize = "cat-file",
        serialize = "ls-tree",
        serialize = "rev-list",
        serialize = "reflog",
        serialize = "merge-tree",
        serialize = "check-ignore",
        serialize = "archive",
        serialize = "config",
        serialize = "remote",
        serialize = "describe",
        serialize = "for-each-ref",
        serialize = "shortlog",
        serialize = "show-ref",
        serialize = "symbolic-ref",
        serialize = "name-rev",
        serialize = "count-objects",
        serialize = "range-diff",
        serialize = "whatchanged",
        serialize = "var"
    )]
    Looks,
    #[strum(
        serialize = "add",
        serialize = "commit",
        serialize = "push",
        serialize = "fetch",
        serialize = "pull",
        serialize = "merge",
        serialize = "worktree",
        serialize = "checkout",
        serialize = "switch",
        serialize = "rebase",
        serialize = "reset",
        serialize = "stash",
        serialize = "rm",
        serialize = "mv",
        serialize = "tag",
        serialize = "cherry-pick",
        serialize = "revert",
        serialize = "restore",
        serialize = "apply",
        serialize = "am",
        serialize = "clean",
        serialize = "init",
        serialize = "clone",
        serialize = "gc",
        serialize = "prune",
        serialize = "update-ref",
        serialize = "update-index",
        serialize = "notes",
        serialize = "bisect"
    )]
    Changes,
}

#[derive(strum::EnumString, Clone, Copy, Debug)]
enum GhVerb {
    #[strum(serialize = "run watch")]
    Watches,
    #[strum(
        serialize = "api",
        serialize = "pr view",
        serialize = "pr list",
        serialize = "pr diff",
        serialize = "pr checks",
        serialize = "run view",
        serialize = "run list",
        serialize = "issue view",
        serialize = "issue list",
        serialize = "workflow list",
        serialize = "workflow view",
        serialize = "run download",
        serialize = "repo view",
        serialize = "release view",
        serialize = "release list",
        serialize = "search",
        serialize = "auth status",
        serialize = "pr status"
    )]
    Looks,
    #[strum(
        serialize = "pr create",
        serialize = "pr merge",
        serialize = "pr edit",
        serialize = "pr close",
        serialize = "pr comment",
        serialize = "pr update-branch",
        serialize = "run rerun",
        serialize = "run cancel",
        serialize = "workflow run",
        serialize = "pr ready",
        serialize = "pr reopen",
        serialize = "pr review",
        serialize = "issue create",
        serialize = "issue comment",
        serialize = "issue close",
        serialize = "label"
    )]
    Changes,
}

#[derive(strum::EnumString, Clone, Copy, Debug)]
#[strum(serialize_all = "lowercase")]
enum DesignVerb {
    #[strum(serialize = "lint", serialize = "scoped")]
    Lint,
    Wait,
    #[strum(serialize = "ledger", serialize = "version")]
    Ledger,
    #[strum(serialize = "ingest", serialize = "reconcile", serialize = "hook")]
    Drives,
}

impl Grammar for ServedVerb {
    type Unread = Unread;

    fn parsed(tool: &str) -> Result<ServedVerb, Unread> {
        match Whole::tokens(tool).as_deref() {
            Some([Served::Server, Served::Verb(verb), ..]) => Ok(*verb),
            Some(_) | None => Err(Unread),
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
        match Tool::from_str(tool.name.inner()).ignoring(Ignored::Unclassed) {
            Some(Tool::Looked) => vec![Activity::Read],
            Some(Tool::Wrote) => vec![Activity::Write],
            Some(Tool::Waited) => vec![Activity::Wait],
            Some(Tool::Directed) => vec![Activity::Coordinate],
            Some(Tool::Shell) => Activity::shell(tool.target.as_ref()),
            None => vec![Activity::served(&tool.name)],
        }
    }

    fn served(name: &ToolName) -> Activity {
        match ServedVerb::read(name.inner()) {
            Some(ServedVerb::Looks) => Activity::Read,
            Some(ServedVerb::Changes) => Activity::Coordinate,
            None => Activity::Unclassified(Unknown::Tool(name.clone())),
        }
    }

    fn located(tool: &ToolSpent, cwd: &Location) -> Option<Location> {
        let target = tool.target.as_ref()?.read();
        match Tool::from_str(tool.name.inner()).ignoring(Ignored::Unclassed)? {
            Tool::Looked | Tool::Wrote => Location::from(target).absolute().map(Location::normalized),
            Tool::Shell => {
                let ended = Directory::after(target, Reach::Compound).ignoring(Ignored::Unclassed)?;
                match ended {
                    Directory::Started => None,
                    Directory::Changed(_) | Directory::Unknown => Worktrees::directed(cwd, &ended),
                }
            }
            Tool::Waited | Tool::Directed => None,
        }
    }

    fn shell(command: Option<&Body>) -> Vec<Activity> {
        let said = command.map_or("", Body::read);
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
        match Act::read(said, Reach::Compound).map(|acts| acts.iter().filter_map(classed).collect::<BTreeSet<_>>()) {
            Err(unreadable) => vec![Activity::Unclassified(Unknown::Unread(Spoken(unreadable.span().to_owned())))],
            Ok(kinds) if kinds.iter().all(|kind| *kind == Activity::Read) => vec![Activity::Read],
            Ok(kinds) => kinds.into_iter().filter(|kind| *kind != Activity::Read).collect(),
        }
    }

    fn ran(ran: &Ran) -> Option<Activity> {
        let program = || Activity::Unclassified(Unknown::Program(Spoken(ran.program().to_owned())));
        let said =
            ran.spoken().first().map_or_else(|| ran.program().to_owned(), |verb| format!("{} {verb}", ran.program()));
        let unknown = || Activity::Unclassified(Unknown::Program(Spoken(said.clone())));
        match Program::from_str(ran.program()).ignoring(Ignored::Unclassed) {
            Some(Program::Builds) => Some(Activity::Verify),
            Some(Program::Sleeps) => Some(Activity::Wait),
            Some(Program::Neutral) => None,
            Some(Program::Directs) => Some(Activity::Coordinate),
            Some(Program::Reads) => Some(Activity::Read),
            Some(Program::Writes) => Some(Activity::Write),
            Some(Program::Git) => Some(match Activity::spoken::<GitVerb>(ran) {
                Some(GitVerb::Looks) => Activity::Read,
                Some(GitVerb::Changes) => Activity::Coordinate,
                None => unknown(),
            }),
            Some(Program::Gh) => Some(match Activity::spoken::<GhVerb>(ran) {
                Some(GhVerb::Watches) => Activity::Wait,
                Some(GhVerb::Looks) => Activity::Read,
                Some(GhVerb::Changes) => Activity::Coordinate,
                None => unknown(),
            }),
            Some(Program::Design) => Some(match Activity::spoken::<DesignVerb>(ran) {
                Some(DesignVerb::Lint) => Activity::Verify,
                Some(DesignVerb::Wait) => Activity::Wait,
                Some(DesignVerb::Ledger) => Activity::Read,
                Some(DesignVerb::Drives) => Activity::Coordinate,
                None => unknown(),
            }),
            None => Some(program()),
        }
    }

    fn spoken<Verb: FromStr>(ran: &Ran) -> Option<Verb> {
        let spoken = ran.spoken();
        let both = Verb::from_str(&spoken.join(" ")).ignoring(Ignored::Unclassed);
        both.or_else(|| spoken.first().and_then(|verb| Verb::from_str(verb).ignoring(Ignored::Unclassed)))
    }
}
