use std::process::ExitCode;
use std::sync::Mutex;

use failure_derive::Embedded;
use invariants::{Ignoring, Unpoisoned, ignored};
use newtype_derive::{Display, Newtype};
use port_core::{
    Ask, Calls, Counted, Held, Op, OpName, Pass, Port, Release, ReleaseReceipt, Released, Resource, Run, Serve,
    Snapshot,
};
use test_failure::{Embedded, Failed, Location};

#[derive(Embedded)]
#[embedded("laws.txt")]
struct Goldens;

ignored! {
    enum Ignored {
        Unlocked => "a fallible lock that fails holds nothing, as an optional lock that finds none",
    }
}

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

#[derive(Debug)]
struct SessionLock {
    lockable: Lockable,
}

impl Resource for SessionLock {
    const NAME: OpName = OpName::new(concat!(module_path!(), "::SessionLock"));
    const RELEASE: OpName = OpName::new(concat!(module_path!(), "::SessionLock::release"));
}

impl SessionLock {
    fn broken(&mut self) -> Lockable {
        std::mem::replace(&mut self.lockable, Lockable::Broken)
    }
}

impl Release for SessionLock {
    type Failure = Gone;

    fn release(&mut self, pass: Pass<'_, Released<SessionLock>>) -> Result<ReleaseReceipt, Gone> {
        (self.lockable == Lockable::Intact).then_some(pass).map(Pass::released).ok_or(Gone)
    }
}

#[derive(Debug)]
struct Sessions;

#[derive(Debug)]
struct ReadFrom(Session, Offset);

#[derive(Debug)]
struct Lock(Session);

#[derive(Debug)]
struct TryLock(Session);

#[derive(Debug)]
struct LockBare(Session);

#[derive(Debug)]
struct Clear;

#[derive(Debug)]
struct Queried<Q: Query>(Q);

trait Query: Op {
    type Rows;

    fn answered(&self, rows: &[Session]) -> Self::Rows;
}

struct Count;

struct Names;

impl Op for Sessions {
    const NAME: OpName = OpName::new(concat!(module_path!(), "::Sessions"));
}

impl Ask for Sessions {
    type Answer = Vec<Session>;
}

impl Op for ReadFrom {
    const NAME: OpName = OpName::new(concat!(module_path!(), "::ReadFrom"));
}

impl Ask for ReadFrom {
    type Answer = Vec<Session>;
}

impl Op for Lock {
    const NAME: OpName = OpName::new(concat!(module_path!(), "::Lock"));
}

impl Ask for Lock {
    type Answer = Result<SessionLock, Gone>;
}

impl Op for TryLock {
    const NAME: OpName = OpName::new(concat!(module_path!(), "::TryLock"));
}

impl Ask for TryLock {
    type Answer = Option<SessionLock>;
}

impl Op for LockBare {
    const NAME: OpName = OpName::new(concat!(module_path!(), "::LockBare"));
}

impl Ask for LockBare {
    type Answer = SessionLock;
}

impl Op for Clear {
    const NAME: OpName = OpName::new(concat!(module_path!(), "::Clear"));
}

impl Ask for Clear {
    type Answer = ();
}

impl<Q: Query> Ask for Queried<Q> {
    type Answer = Q::Rows;
}

impl Op for Count {
    const NAME: OpName = OpName::new(concat!(module_path!(), "::Count"));
}

impl Op for Names {
    const NAME: OpName = OpName::new(concat!(module_path!(), "::Names"));
}

#[derive(Debug, Default)]
struct Memory {
    sessions: Mutex<Vec<Session>>,
}

impl<Q: Query> Op for Queried<Q> {
    const NAME: OpName = Q::NAME;
}

impl Query for Count {
    type Rows = Tally;

    fn answered(&self, rows: &[Session]) -> Tally {
        Tally(rows.len())
    }
}

impl Query for Names {
    type Rows = Vec<Session>;

    fn answered(&self, rows: &[Session]) -> Vec<Session> {
        rows.to_vec()
    }
}

impl Serve<Clear> for Memory {
    fn served(&self, _pass: Pass<'_, Clear>, _: Clear) {}
}

impl<Q: Query> Serve<Queried<Q>> for Memory {
    fn served(&self, _pass: Pass<'_, Queried<Q>>, Queried(query): Queried<Q>) -> Q::Rows {
        query.answered(&self.sessions.lock().unpoisoned())
    }
}

impl Serve<Sessions> for Memory {
    fn served(&self, _pass: Pass<'_, Sessions>, _: Sessions) -> Vec<Session> {
        self.sessions.lock().unpoisoned().clone()
    }
}

impl Serve<ReadFrom> for Memory {
    fn served(&self, _pass: Pass<'_, ReadFrom>, ReadFrom(session, at): ReadFrom) -> Vec<Session> {
        vec![session; at.0.saturating_add(1)]
    }
}

impl Serve<Lock> for Memory {
    fn served(&self, _pass: Pass<'_, Lock>, Lock(session): Lock) -> Result<SessionLock, Gone> {
        Ok(SessionLock::of(&session))
    }
}

impl Serve<TryLock> for Memory {
    fn served(&self, _pass: Pass<'_, TryLock>, TryLock(session): TryLock) -> Option<SessionLock> {
        Some(SessionLock::of(&session))
    }
}

impl Serve<LockBare> for Memory {
    fn served(&self, _pass: Pass<'_, LockBare>, LockBare(session): LockBare) -> SessionLock {
        SessionLock::of(&session)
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
            Said(format!("{:?}", [(); 3].map(|()| port.ask(Sessions).len())))
        }),
        Scenario(Title("an answer fed into the next ask counts both ops"), Seeded(&["a", "b"]), |port| {
            let read = port.ask(Sessions).into_iter().map(|session| port.ask(ReadFrom(session, Offset(0))));
            Said(format!("{:?}", read.collect::<Vec<Vec<Session>>>()))
        }),
        Scenario(Title("scoped threads"), Seeded(&["a"]), |port| {
            Said(format!(
                "{:?}",
                std::thread::scope(|scope| [(); 4].map(|()| scope.spawn(|| port.ask(Sessions))).len())
            ))
        }),
        Scenario(Title("runs keep their own counts"), Seeded(&["a"]), |port| {
            Said(format!("{} {:?}", port.ask(Sessions).len(), Scenario::ALL.get(1).map(Scenario::shown)))
        }),
        Scenario(Title("ops list in name order"), Seeded(&["a"]), |port| {
            Said(format!(
                "{:?} {:?} {:?}",
                port.ask(ReadFrom(Session::a(), Offset(1))),
                port.ask(Sessions).len(),
                port.acquire(Lock(Session::a())).map(Held::end)
            ))
        }),
        Scenario(Title("per-type ops"), Seeded(&["a", "b"]), |port| {
            Said(format!("{} {} {:?}", port.ask(Queried(Count)), port.ask(Queried(Count)), port.ask(Queried(Names))))
        }),
        Scenario(Title("a fallible lock dropped"), Seeded(&[]), |port| {
            Said(format!(
                "{:?}",
                port.acquire(Lock(Session::a()))
                    .ignoring(Ignored::Unlocked)
                    .map(|held| held.using(|lock| lock.lockable))
            ))
        }),
        Scenario(Title("an optional lock dropped"), Seeded(&[]), |port| {
            Said(format!("{:?}", port.acquire(TryLock(Session::a())).map(|held| held.using(|lock| lock.lockable))))
        }),
        Scenario(Title("a bare lock dropped"), Seeded(&[]), |port| {
            Said(format!("{:?}", port.acquire(LockBare(Session::a())).using(|lock| lock.lockable)))
        }),
        Scenario(Title("a broken lock ended"), Seeded(&[]), |port| {
            Said(format!("{:?}", port.acquire(Lock(Session("broken".to_owned()))).map(Held::end)))
        }),
        Scenario(Title("a broken lock dropped"), Seeded(&[]), |port| {
            Said(format!(
                "{:?}",
                port.acquire(Lock(Session("broken".to_owned()))).map(|held| held.using(|lock| lock.lockable))
            ))
        }),
        Scenario(Title("a lock changed through its hold"), Seeded(&[]), |port| {
            Scenario::changed(port.acquire(LockBare(Session::a())))
        }),
        Scenario(Title("an op that answers nothing"), Seeded(&[]), |port| Said(format!("{:?}", port.ask(Clear)))),
        Scenario(Title("names"), Seeded(&[]), |_| {
            let names = [SessionLock::NAME, Released::<SessionLock>::NAME, Count::NAME, Queried::<Count>::NAME]
                .map(|name| name.to_string());
            Said(names.join(" "))
        }),
    ];

    fn changed(mut held: Held<'_, SessionLock>) -> Said {
        let reached = held.changing(SessionLock::broken);
        Said(format!("{reached:?} {:?}", held.end()))
    }

    fn shown(&self) -> Said {
        let run = Run::root();
        let seeded = self.1.0.iter().map(|name| Session((*name).to_owned())).collect();
        let port = run.port(Memory { sessions: Mutex::new(seeded) });
        let said = (self.2)(&port);
        drop(port);
        let snapshot: Snapshot = run.finish();
        let counted: Vec<String> = snapshot.iter().map(|counted: Counted| counted.shown().to_string()).collect();
        let sessions: Calls = snapshot.calls::<Sessions>();
        Said(format!("{}: {}; {sessions} sessions in [{}]\n", self.0.0, said.0, counted.join(", ")))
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
    Goldens::tree().golden(&Location::from("laws.txt")).checked(shown)
}
