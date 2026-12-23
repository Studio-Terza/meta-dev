use std::io::{self, Read, Write};
use std::iter;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use file_ports::{Fault, Text};
use invariants::Ignoring;
use port_core::Serve;
use port_derive::Real;
use timer_ports::{Elapsed, Timeout, Wall};
use toml_derive::Configured;
use toml_ports::Configured;

use crate::call::Awaited;
use crate::ignored::Ignored;
use crate::{Call, DispatchFailure, Fan, Ran};

#[derive(Real, Clone, Copy, Debug, Default)]
pub struct SystemShell;

#[derive(Configured, serde::Deserialize, Clone, Copy, Debug)]
#[configured("system_shell.toml")]
struct Pace {
    slice: Timeout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Exited(ExitStatus);

#[derive(Debug)]
struct Running {
    pid: Text,
    waiting: Receiver<Result<Exited, Fault>>,
    awaited: Awaited,
    reading: Option<JoinHandle<Result<Text, Fault>>>,
    complaining: Option<JoinHandle<Result<Text, Fault>>>,
}

#[derive(Debug)]
enum Launched {
    Running(Running),
    Detached(Ran),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Waited {
    Exited(Exited),
    Overdue,
}

impl SystemShell {
    fn launched(call: &Call) -> Result<Launched, DispatchFailure> {
        let mut child = Command::from(call).spawn().map_err(|refused| DispatchFailure::Spawn(Fault::from(refused)))?;
        let pid = Text::told(&child.id());
        match call.awaited(Wall::now()) {
            Awaited::Never => Ok(Launched::Detached(Ran::Succeeded(pid))),
            awaited @ (Awaited::Until(_) | Awaited::Ending) => {
                let fed = call.made(|_program, _arguments, fed| fed.cloned());
                fed.zip(child.stdin.take()).map_or_default(|(input, mut stdin)| {
                    thread::spawn(move || stdin.write_all(input.as_ref().as_bytes()).ignoring(Ignored::Unfed));
                });
                let reading = child.stdout.take().map(SystemShell::read);
                let complaining = child.stderr.take().map(SystemShell::read);
                let (sending, waiting) = mpsc::channel();
                let mut waited = move || child.wait().map(Exited).map_err(Fault::from);
                thread::spawn(move || sending.send(waited()).ignoring(Ignored::Unsent));
                Ok(Launched::Running(Running { pid, waiting, awaited, reading, complaining }))
            }
        }
    }

    fn read(stream: impl Read + Send + 'static) -> JoinHandle<Result<Text, Fault>> {
        thread::spawn(move || Ok(Text::new(io::read_to_string(stream)?)))
    }

    fn finished(launched: Launched) -> Result<Ran, DispatchFailure> {
        match launched {
            Launched::Running(running) => running.exited(),
            Launched::Detached(ran) => Ok(ran),
        }
    }

    fn awaited(launched: Vec<Result<Launched, DispatchFailure>>) -> Vec<Result<Ran, DispatchFailure>> {
        launched.into_iter().map(|started| started.and_then(SystemShell::finished)).collect()
    }

    fn collected(reading: Option<JoinHandle<Result<Text, Fault>>>) -> Result<Text, DispatchFailure> {
        let text = reading
            .map(|handle| handle.join().map_err(|_panicked| DispatchFailure::Unjoined))
            .transpose()?
            .transpose()
            .map_err(DispatchFailure::Collect)?;
        Ok(text.unwrap_or_default())
    }
}

impl Running {
    fn exited(mut self) -> Result<Ran, DispatchFailure> {
        match self.waited()? {
            Waited::Exited(Exited(status)) => {
                let printed = SystemShell::collected(self.reading.take())?;
                let complained = SystemShell::collected(self.complaining.take())?;
                Ok(if status.success() { Ran::Succeeded(printed) } else { Ran::Failed(printed, complained) })
            }
            Waited::Overdue => Ok(Ran::Overdue),
        }
    }

    fn waited(&self) -> Result<Waited, DispatchFailure> {
        let pace = Pace::configured()?;
        let heard = iter::successors(Some(Wall::now()), |_before| Some(Wall::now()))
            .map_while(|now| self.awaited.slice(now, pace.slice))
            .find_map(|slice| self.sliced(slice).transpose());
        heard.unwrap_or(Ok(Waited::Overdue))
    }

    fn sliced(&self, slice: Elapsed) -> Result<Option<Waited>, DispatchFailure> {
        match self.waiting.recv_timeout(Duration::from(slice)) {
            Ok(Ok(exited)) => Ok(Some(Waited::Exited(exited))),
            Ok(Err(failure)) => Err(DispatchFailure::Collect(failure)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(DispatchFailure::Unjoined),
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let alive = matches!(self.waiting.recv_timeout(Duration::ZERO), Err(RecvTimeoutError::Timeout));
        let group = format!("-{}", self.pid);
        let mut killing = Command::new("kill");
        killing.args(["-KILL", "--", &group]).stderr(Stdio::null());
        let signalled = alive.then(|| killing.status().ignoring(Ignored::Unsignalled)).flatten();
        signalled.map_or_default(|_sent| {
            self.waiting.recv_timeout(Duration::from_secs(1)).ignoring(Ignored::Unreaped);
        });
    }
}

impl Serve<Call> for SystemShell {
    fn ask(&self, call: Call) -> Result<Ran, DispatchFailure> {
        SystemShell::launched(&call).and_then(SystemShell::finished)
    }
}

impl Serve<Fan> for SystemShell {
    fn ask(&self, fan: Fan) -> Vec<Result<Ran, DispatchFailure>> {
        SystemShell::awaited(fan.calls().iter().map(SystemShell::launched).collect())
    }
}
