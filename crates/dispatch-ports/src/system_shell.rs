use std::io::{self, Read};
use std::iter;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use invariants::Ignoring;
use newtype::Newtype;
use port_core::{Pass, Serve};
use port_derive::Real;
use timer_ports::{Deadline, Elapsed, Timeout, Wall};

use crate::ignored::Ignored;
use crate::started::Pid;
use crate::{Call, Complained, DispatchFailure, Fan, Printed, Ran};

#[derive(Real, Clone, Copy, Debug, Default)]
pub struct SystemShell;

#[derive(Debug)]
pub(crate) struct Running {
    pid: Pid,
    waiting: Receiver<io::Result<ExitStatus>>,
    deadline: Deadline,
    reading: Option<JoinHandle<io::Result<Printed>>>,
    complaining: Option<JoinHandle<io::Result<Printed>>>,
}

#[derive(Debug)]
pub(crate) enum Launched {
    Running(Running),
    Detached(Pid),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Waited {
    Exited(ExitStatus),
    Overdue,
}

impl SystemShell {
    const KILL: &'static str = "kill";
    const SIGNAL: [&'static str; 2] = ["-KILL", "--"];
    const SLICE: u32 = 60;

    pub(crate) fn launched(call: &Call) -> Result<Launched, DispatchFailure> {
        match call.streams() {
            Some(streams) => SystemShell::started(call, streams).map(Launched::Running),
            None => SystemShell::detached(call).map(Launched::Detached),
        }
    }

    fn detached(call: &Call) -> Result<Pid, DispatchFailure> {
        let child = call
            .command()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(DispatchFailure::Spawn)?;
        Pid::try_from(&child)
    }

    fn started(call: &Call, [stdout, stderr]: [Stdio; 2]) -> Result<Running, DispatchFailure> {
        let mut child =
            call.command().stdin(call.input()).stdout(stdout).stderr(stderr).spawn().map_err(DispatchFailure::Spawn)?;
        child.stdin.take().map_or_default(|stdin| call.feed(stdin));
        let reading = child.stdout.take().map(SystemShell::read);
        let complaining = child.stderr.take().map(SystemShell::read);
        let pid = Pid::try_from(&child)?;
        let (sending, waiting) = mpsc::channel();
        thread::spawn(move || sending.send(child.wait()).ignoring(Ignored::Unsent));
        let deadline = call.deadline(Wall::now());
        Ok(Running { pid, waiting, deadline, reading, complaining })
    }

    fn read(mut stream: impl Read + Send + 'static) -> JoinHandle<io::Result<Printed>> {
        thread::spawn(move || {
            let mut text = String::new();
            stream.read_to_string(&mut text).map(|_read| Printed::new(text))
        })
    }

    fn awaited(launched: Vec<Result<Launched, DispatchFailure>>) -> Vec<Result<Ran, DispatchFailure>> {
        launched.into_iter().map(|started| started.and_then(SystemShell::finished)).collect()
    }

    fn finished(launched: Launched) -> Result<Ran, DispatchFailure> {
        match launched {
            Launched::Running(running) => SystemShell::exited(running),
            Launched::Detached(pid) => Ok(Ran::Succeeded(Printed::new(pid.to_string()))),
        }
    }

    fn exited(mut running: Running) -> Result<Ran, DispatchFailure> {
        match SystemShell::waited(&running.waiting, running.deadline)? {
            Waited::Exited(status) => {
                let printed = SystemShell::collected(running.reading.take())?;
                let complained = Complained::from(SystemShell::collected(running.complaining.take())?);
                Ok(if status.success() { Ran::Succeeded(printed) } else { Ran::Failed(printed, complained) })
            }
            Waited::Overdue => Ok(Ran::Overdue),
        }
    }

    fn waited(waiting: &Receiver<io::Result<ExitStatus>>, deadline: Deadline) -> Result<Waited, DispatchFailure> {
        let heard = iter::successors(Some(Wall::now()), |_before| Some(Wall::now()))
            .map_while(|now| deadline.slice(now, Timeout::new(SystemShell::SLICE)))
            .find_map(|left| SystemShell::sliced(waiting, left));
        heard.unwrap_or(Ok(Waited::Overdue))
    }

    fn sliced(waiting: &Receiver<io::Result<ExitStatus>>, left: Elapsed) -> Option<Result<Waited, DispatchFailure>> {
        match left.awaited(waiting) {
            Ok(Ok(status)) => Some(Ok(Waited::Exited(status))),
            Ok(Err(failure)) => Some(Err(DispatchFailure::Collect(failure))),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Err(DispatchFailure::Unjoined)),
        }
    }

    fn collected(reading: Option<JoinHandle<io::Result<Printed>>>) -> Result<Printed, DispatchFailure> {
        let text = reading
            .map(|handle| handle.join().map_err(|_panicked| DispatchFailure::Unjoined))
            .transpose()?
            .transpose()
            .map_err(DispatchFailure::Collect)?;
        Ok(text.unwrap_or_default())
    }
}

impl Running {
    const REAPING: Duration = Duration::from_secs(1);

    fn slain(pid: Pid) -> io::Result<ExitStatus> {
        Command::new(SystemShell::KILL).args(SystemShell::SIGNAL).arg(format!("-{pid}")).stderr(Stdio::null()).status()
    }

    fn alive(&self) -> Option<Waited> {
        match self.waiting.recv_timeout(Duration::ZERO) {
            Err(RecvTimeoutError::Timeout) => Some(Waited::Overdue),
            Ok(..) | Err(RecvTimeoutError::Disconnected) => None,
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let signalled = self.alive().and_then(|_running| Running::slain(self.pid).ignoring(Ignored::Unsignalled));
        signalled.map_or_default(|_sent| {
            self.waiting.recv_timeout(Running::REAPING).ignoring(Ignored::Unreaped);
        });
    }
}

impl Serve<Call> for SystemShell {
    fn served(&self, _pass: Pass<'_, Call>, call: Call) -> Result<Ran, DispatchFailure> {
        SystemShell::launched(&call).and_then(SystemShell::finished)
    }
}

impl Serve<Fan> for SystemShell {
    fn served(&self, _pass: Pass<'_, Fan>, fan: Fan) -> Vec<Result<Ran, DispatchFailure>> {
        SystemShell::awaited(fan.launched())
    }
}
