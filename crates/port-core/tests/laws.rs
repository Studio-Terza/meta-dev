use std::process::ExitCode;
use std::sync::Mutex;

use invariants::{Ignoring, Unpoisoned, ignored};
use newtype::{Display, Newtype, Wrapping};
use port_core::{
    Calls, Counted, Held, Measured, Metered, Op, Pass, Port, Release, ReleaseReceipt, Released, Resource, Run, port,
};
use test_failure::Failed;

ignored! {
    enum Ignored {
        Unlocked => "a fallible lock that fails holds nothing, as an optional lock that finds none",
    }
}

const GOLDEN: &str = "tests/laws.txt";

#[derive(Newtype, Debug, Clone, PartialEq, Eq)]
struct Session(String);

#[derive(Newtype, Debug, Clone, Copy, PartialEq, Eq)]
struct Offset(usize);

#[derive(Newtype, Display, Debug, Clone, Copy, PartialEq, Eq)]
struct Tally(usize);

#[derive(Newtype, Debug, Clone, PartialEq, Eq)]
struct Said(String);

#[derive(Newtype, Debug, Clone, Copy, PartialEq, Eq)]
struct Title(&'static str);

#[derive(Newtype, Debug, Clone, Copy, PartialEq, Eq)]
struct Seeded(&'static [&'static str]);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the session lock was already gone")]
struct Gone;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lockable {
    Intact,
    Broken,
}

#[derive(Debug, Resource)]
struct SessionLock {
    lockable: Lockable,
}

impl Release for SessionLock {
    type Failure = Gone;

    fn release(&mut self, pass: Pass<'_, Released<SessionLock>>) -> Result<ReleaseReceipt, Gone> {
        (self.lockable == Lockable::Intact).then_some(pass).map(Pass::released).ok_or(Gone)
    }
}

#[port]
trait Transcripts {
    fn sessions(&self) -> Vec<Session>;
    fn read_from(&self, session: &Session, at: Offset) -> Vec<Session>;
    fn lock(&self, session: &Session) -> Result<Held<'_, SessionLock>, Gone>;
    fn try_lock(&self, session: &Session) -> Option<Held<'_, SessionLock>>;
    fn lock_bare(&self, session: &Session) -> Held<'_, SessionLock>;

    fn read_all(&self) -> Vec<Vec<Session>> {
        self.sessions().iter().map(|session| self.read_from(session, Offset(0))).collect()
    }
}

#[port]
trait SessionCache {
    fn clear(&self);
}

#[port]
trait Queries {
    #[op(Q)]
    fn ask<Q: Query>(&self, query: &Q) -> Q::Answer;
}

trait Query: Op {
    type Answer;

    fn answered(&self, rows: &[Session]) -> Self::Answer;
}

#[derive(Op)]
struct Count;

#[derive(Op)]
struct Names;

#[derive(Debug, Default)]
struct Memory {
    sessions: Mutex<Vec<Session>>,
}

impl Query for Count {
    type Answer = Tally;

    fn answered(&self, rows: &[Session]) -> Tally {
        Tally(rows.len())
    }
}

impl Query for Names {
    type Answer = Vec<Session>;

    fn answered(&self, rows: &[Session]) -> Vec<Session> {
        rows.to_vec()
    }
}

impl SessionCacheFiller for Memory {
    fn clear(&self, _pass: Pass<'_, session_cache_ops::Clear>) {}
}

impl QueriesFiller for Memory {
    fn ask<Q: Query>(&self, _pass: Pass<'_, Q>, query: &Q) -> Q::Answer {
        query.answered(&self.sessions.lock().unpoisoned())
    }
}

impl TranscriptsFiller for Memory {
    fn sessions(&self, _pass: Pass<'_, transcripts_ops::Sessions>) -> Vec<Session> {
        self.sessions.lock().unpoisoned().clone()
    }

    fn read_from(&self, _pass: Pass<'_, transcripts_ops::ReadFrom>, session: &Session, at: Offset) -> Vec<Session> {
        vec![session.clone(); at.0.saturating_add(1)]
    }

    fn lock(&self, _pass: Pass<'_, transcripts_ops::Lock>, session: &Session) -> Result<SessionLock, Gone> {
        Ok(SessionLock::of(session))
    }

    fn try_lock(&self, _pass: Pass<'_, transcripts_ops::TryLock>, session: &Session) -> Option<SessionLock> {
        Some(SessionLock::of(session))
    }

    fn lock_bare(&self, _pass: Pass<'_, transcripts_ops::LockBare>, session: &Session) -> SessionLock {
        SessionLock::of(session)
    }
}

impl SessionLock {
    fn of(session: &Session) -> SessionLock {
        SessionLock { lockable: if session.0 == "broken" { Lockable::Broken } else { Lockable::Intact } }
    }
}

struct Scenario(Title, Seeded, for<'run, 'port> fn(&'port Port<'run, Memory>) -> Said);

impl Scenario {
    const ALL: [Scenario; 15] = [
        Scenario(Title("no calls"), Seeded(&[]), |_| Said(String::new())),
        Scenario(Title("each call counts once"), Seeded(&["a"]), |port| {
            Said(format!("{:?}", [(); 3].map(|()| port.sessions().len())))
        }),
        Scenario(Title("a provided method counts its calls"), Seeded(&["a", "b"]), |port| {
            Said(format!("{:?}", Scenario::metered(port).read_all()))
        }),
        Scenario(Title("scoped threads"), Seeded(&["a"]), |port| {
            Said(format!("{:?}", std::thread::scope(|scope| [(); 4].map(|()| scope.spawn(|| port.sessions())).len())))
        }),
        Scenario(Title("runs keep their own counts"), Seeded(&["a"]), |port| {
            Said(format!("{} {:?}", port.sessions().len(), Scenario::ALL.get(1).map(Scenario::shown)))
        }),
        Scenario(Title("ops list in name order"), Seeded(&["a"]), |port| {
            Said(format!(
                "{:?} {:?} {:?}",
                port.read_from(&Session::a(), Offset(1)),
                port.sessions().len(),
                port.lock(&Session::a()).map(Held::end)
            ))
        }),
        Scenario(Title("per-type ops"), Seeded(&["a", "b"]), |port| {
            Said(format!("{} {} {:?}", port.ask(&Count), port.ask(&Count), port.ask(&Names)))
        }),
        Scenario(Title("a fallible lock dropped"), Seeded(&[]), |port| {
            Said(format!("{:?}", port.lock(&Session::a()).ignoring(Ignored::Unlocked).map(|held| held.lockable)))
        }),
        Scenario(Title("an optional lock dropped"), Seeded(&[]), |port| {
            Said(format!("{:?}", port.try_lock(&Session::a()).map(|held| held.lockable)))
        }),
        Scenario(Title("a bare lock dropped"), Seeded(&[]), |port| {
            Said(format!("{:?}", port.lock_bare(&Session::a()).lockable))
        }),
        Scenario(Title("a broken lock ended"), Seeded(&[]), |port| {
            Said(format!("{:?}", port.lock(&Session("broken".to_owned())).map(Held::end)))
        }),
        Scenario(Title("a broken lock dropped"), Seeded(&[]), |port| {
            Said(format!("{:?}", port.lock(&Session("broken".to_owned())).map(|held| held.lockable)))
        }),
        Scenario(Title("a lock changed through its hold"), Seeded(&[]), |port| {
            Scenario::changed(port.lock_bare(&Session::a()))
        }),
        Scenario(Title("a two-word trait"), Seeded(&[]), |port| Said(format!("{:?}", SessionCache::clear(port)))),
        Scenario(Title("names"), Seeded(&[]), |_| {
            Said(format!("{} {} {}", SessionLock::NAME, Released::<SessionLock>::NAME, Count::NAME))
        }),
    ];

    fn metered<Ported: Metered>(port: &Ported) -> &Ported {
        port
    }

    fn changed(mut held: Held<'_, SessionLock>) -> Said {
        let reached = held.lockable;
        held.lockable = Lockable::Broken;
        Said(format!("{reached:?} {:?}", held.end()))
    }

    fn shown(&self) -> Said {
        let run = Run::root();
        let seeded = self.1.0.iter().map(|name| Session((*name).to_owned())).collect();
        let port = run.port(Memory { sessions: Mutex::new(seeded) });
        let said = (self.2)(&port);
        drop(port);
        let measured: Measured = run.finish();
        let counted: Vec<String> = measured
            .snapshot()
            .iter()
            .map(|counted: Counted| format!("{} {}", counted.name(), counted.calls().into_inner()))
            .collect();
        let sessions: Calls = measured.snapshot().calls::<transcripts_ops::Sessions>();
        let settled = match measured.settled() {
            Ok(_snapshot) => "settled".to_owned(),
            Err(failures) => failures.to_string(),
        };
        Said(format!(
            "{}: {}; {} sessions in [{}]; {settled}\n",
            self.0.0,
            said.0,
            sessions.into_inner(),
            counted.join(", ")
        ))
    }
}

impl Session {
    fn a() -> Session {
        Session("a".to_owned())
    }
}

#[test]
fn every_scenario_counts_and_releases_as_its_golden_says() -> Result<ExitCode, Failed> {
    let shown: String = Scenario::ALL.iter().map(|scenario| scenario.shown().0).collect();
    test_failure::golden!(GOLDEN).checked(shown)
}
