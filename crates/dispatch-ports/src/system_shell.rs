use std::io::{self, Read, Write};
use std::iter;
use std::process::{ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use invariants::Ignoring;
use port_core::{Pass, Serve};
use port_derive::Real;
use timer_ports::{Deadline, Elapsed, Timeout, Wall};

use crate::ignored::Ignored;
use crate::shell::Output;
use crate::{Call, Complained, DispatchFailure, Fan, Printed, Ran};

#[derive(Real, Clone, Copy, Debug, Default)]
pub struct SystemShell;

#[derive(Debug)]
struct Running {
    pid: u32,
    waiting: Receiver<io::Result<ExitStatus>>,
    deadline: Deadline,
    reading: Option<JoinHandle<io::Result<String>>>,
    complaining: Option<JoinHandle<io::Result<String>>>,
}

#[derive(Debug)]
enum Launched {
    Running(Running),
    Detached(Ran),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Waited {
    Exited(ExitStatus),
    Overdue,
}

impl SystemShell {
    const KILL: &'static str = "kill";
    const SIGNAL: [&'static str; 2] = ["-KILL", "--"];
    const SLICE: Timeout = Timeout::new(60);

    fn launched(call: &Call) -> Result<Launched, DispatchFailure> {
        call.commanded(|output, mut command| match output {
            Output::Captured => {
                SystemShell::started(call, command.stdout(Stdio::piped()).stderr(Stdio::piped())).map(Launched::Running)
            }
            Output::Inherited => {
                let inherited = command.stdout(Stdio::inherit()).stderr(Stdio::inherit());
                SystemShell::started(call, inherited).map(Launched::Running)
            }
            Output::Detached => SystemShell::detached(command).map(Launched::Detached),
        })
    }

    fn detached(mut command: Command) -> Result<Ran, DispatchFailure> {
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(DispatchFailure::Spawn)?;
        Ok(Ran::Succeeded(Printed::new(child.id().to_string())))
    }

    fn started(call: &Call, command: &mut Command) -> Result<Running, DispatchFailure> {
        let input = call.input().map_or_else(Stdio::null, |_fed| Stdio::piped());
        let mut child = command.stdin(input).spawn().map_err(DispatchFailure::Spawn)?;
        call.input().zip(child.stdin.take()).map_or_default(|(fed, stdin)| SystemShell::fed(fed.to_owned(), stdin));
        let reading = child.stdout.take().map(SystemShell::read);
        let complaining = child.stderr.take().map(SystemShell::read);
        let pid = child.id();
        let (sending, waiting) = mpsc::channel();
        thread::spawn(move || sending.send(child.wait()).ignoring(Ignored::Unsent));
        let deadline = call.deadline(Wall::now());
        Ok(Running { pid, waiting, deadline, reading, complaining })
    }

    fn fed(input: String, mut stdin: ChildStdin) {
        thread::spawn(move || stdin.write_all(input.as_bytes()).ignoring(Ignored::Unfed));
    }

    fn read(mut stream: impl Read + Send + 'static) -> JoinHandle<io::Result<String>> {
        thread::spawn(move || {
            let mut text = String::new();
            stream.read_to_string(&mut text).map(|_read| text)
        })
    }

    fn awaited(launched: Vec<Result<Launched, DispatchFailure>>) -> Vec<Result<Ran, DispatchFailure>> {
        launched.into_iter().map(|started| started.and_then(SystemShell::finished)).collect()
    }

    fn finished(launched: Launched) -> Result<Ran, DispatchFailure> {
        match launched {
            Launched::Running(running) => SystemShell::exited(running),
            Launched::Detached(ran) => Ok(ran),
        }
    }

    fn exited(mut running: Running) -> Result<Ran, DispatchFailure> {
        match SystemShell::waited(&running.waiting, running.deadline)? {
            Waited::Exited(status) => {
                let printed = Printed::new(SystemShell::collected(running.reading.take())?);
                let complained = Complained::new(SystemShell::collected(running.complaining.take())?);
                Ok(if status.success() { Ran::Succeeded(printed) } else { Ran::Failed(printed, complained) })
            }
            Waited::Overdue => Ok(Ran::Overdue),
        }
    }

    fn waited(waiting: &Receiver<io::Result<ExitStatus>>, deadline: Deadline) -> Result<Waited, DispatchFailure> {
        let heard = iter::successors(Some(Wall::now()), |_before| Some(Wall::now()))
            .map_while(|now| deadline.slice(now, SystemShell::SLICE))
            .find_map(|left| SystemShell::sliced(waiting, left));
        heard.unwrap_or(Ok(Waited::Overdue))
    }

    fn sliced(waiting: &Receiver<io::Result<ExitStatus>>, left: Elapsed) -> Option<Result<Waited, DispatchFailure>> {
        let slice = Duration::from(left).min(Duration::from(Elapsed::from(SystemShell::SLICE)));
        match waiting.recv_timeout(slice) {
            Ok(Ok(status)) => Some(Ok(Waited::Exited(status))),
            Ok(Err(failure)) => Some(Err(DispatchFailure::Collect(failure))),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Err(DispatchFailure::Unjoined)),
        }
    }

    fn collected(reading: Option<JoinHandle<io::Result<String>>>) -> Result<String, DispatchFailure> {
        let text = reading
            .map(|handle| handle.join().map_err(|_panicked| DispatchFailure::Unjoined))
            .transpose()?
            .transpose()
            .map_err(DispatchFailure::Collect)?;
        Ok(text.unwrap_or_default())
    }
}

impl Running {
    const REAPING: Timeout = Timeout::new(1);

    fn slain(pid: u32) -> io::Result<ExitStatus> {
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
        let reaping = Duration::from(Elapsed::from(Running::REAPING));
        signalled.map_or_default(|_sent| {
            self.waiting.recv_timeout(reaping).ignoring(Ignored::Unreaped);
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
        SystemShell::awaited(fan.calls().iter().map(SystemShell::launched).collect())
    }
}
