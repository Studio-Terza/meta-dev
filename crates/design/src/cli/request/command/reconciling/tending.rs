use std::num::ParseIntError;

use claude_ports::Resume;
use dispatch_ports::{Pid, Ran, Started, Unanswered};
use file_ports::{Size, Stamp};
use gh_ports::RunStatus;
use machine::{Boxed, Driven, Edge, Next, Refusal, Tail, Tailed, steps};
use newtype::Wrapping;
use process_ports::{Matching, Running, Terminate};
use reconcile::{Session, Tending};
use timer_ports::Timeout;
use transcript_ports::SessionId;

use crate::cli::request::Place;

#[derive(Debug)]
pub struct Tender;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    pub session: SessionId,
    pub transcript: Place,
    pub brief: Place,
    pub workspace: Place,
}

#[derive(Debug)]
pub struct Tends<K> {
    work: Work,
    said: String,
    statuses: Vec<RunStatus>,
    then: K,
}

#[derive(newtype::Ours, serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Tended {
    Working,
    Unseen,
    Unterminated,
    Unresumed,
    Resumed { pid: Pid },
}

#[derive(Next, Debug)]
pub enum Seen<K: Edge<Tended>>
where
    K::Next: Driven,
{
    Done(K::Next),
    Terminating(Boxed<Terminating<K>>),
    Resuming(Boxed<Resuming<K>>),
}

#[derive(Next, Debug)]
pub enum Terminated<K: Edge<Tended>>
where
    K::Next: Driven,
{
    Done(K::Next),
    Resuming(Boxed<Resuming<K>>),
}

impl<K: Edge<Tended>> Tends<K>
where
    K::Next: Driven,
{
    const TAILED: u64 = 0;
    const SECONDS: u32 = 10;

    pub fn begun(work: Work, said: String, statuses: Vec<RunStatus>, then: K) -> Begun<K> {
        let directory = work.workspace.inner().clone();
        let matching = Matching { pattern: format!("--resume {}", work.session), directory };
        let transcript = Tail(work.transcript.file(), Size::new(Tends::<K>::TAILED), Timeout::new(Tends::<K>::SECONDS));
        Begun { matching, transcript, tends: Tends { work, said, statuses, then } }
    }

    fn resumed(self) -> Resuming<K> {
        let Work { session, brief, workspace, .. } = self.work.clone();
        let resume = Resume { said: self.said.clone(), session, brief: brief.inner().clone(), directory: workspace.inner().clone() };
        Resuming { resume, tends: self }
    }
}

#[steps]
impl Tender {
    #[asks(matching: Matching, transcript: Tail)]
    pub fn begun<K: Edge<Tended>>(tends: Tends<K>, matched: Option<Ran>, tailed: Result<Tailed, Refusal>) -> Seen<K>
    where
        K::Next: Driven,
    {
        match (Running::seen(matched), tailed) {
            (Ok(running), Ok(transcript)) => {
                let session = Session { running: running.pids().to_vec(), quiet: transcript.aged.since(Stamp::Touched) };
                match session.tended(tends.statuses.iter().copied()) {
                    Tending::Working => Seen::Done(tends.then.take(Tended::Working)),
                    Tending::Resume => Seen::Resuming(Boxed::new(tends.resumed())),
                    Tending::Replace(pids) => {
                        let directory = tends.work.workspace.inner().clone();
                        let terminate = pids.into_iter().map(|pid| Terminate { pid, directory: directory.clone() });
                        Seen::Terminating(Boxed::new(Terminating { terminate: terminate.collect(), tends }))
                    }
                }
            }
            (Err(_unseen), _) => Seen::Done(tends.then.take(Tended::Unseen)),
            (_, Err(_untailed)) => Seen::Done(tends.then.take(Tended::Unseen)),
        }
    }

    #[asks(terminate: Vec<Terminate>)]
    pub fn terminating<K: Edge<Tended>>(tends: Tends<K>, terminated: Vec<Option<Ran>>) -> Terminated<K>
    where
        K::Next: Driven,
    {
        let refused = terminated.iter().find(|ran| ran.as_ref().and_then(Ran::succeeded).is_none());
        match refused {
            Some(_alive) => Terminated::Done(tends.then.take(Tended::Unterminated)),
            None => Terminated::Resuming(Boxed::new(tends.resumed())),
        }
    }

    #[asks(resume: Resume)]
    pub fn resuming<K: Edge<Tended>>(tends: Tends<K>, started: Result<Started, Unanswered<ParseIntError>>) -> K::Next
    where
        K::Next: Driven,
    {
        let tended = match started {
            Ok(begun) => Tended::Resumed { pid: begun.pid() },
            Err(_unstarted) => Tended::Unresumed,
        };
        tends.then.take(tended)
    }
}
