use std::io::{self, Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use invariants::Ignoring;
use newtype::Wrapping;
use pipeline::{Frontier, Walk, Walked};
use port_core::{Pass, Real, Serve};
use timer_ports::{Deadline, Due, Timeout, Wall};

use crate::ignored::Ignored;
use crate::shell::Output;
use crate::{Call, Complained, DispatchFailure, Fan, Printed, Ran};

#[derive(Real, Clone, Copy, Debug, Default)]
pub struct SystemShell;

#[derive(Debug)]
struct Running {
    child: Child,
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

#[derive(Debug)]
struct Polling<'child> {
    child: &'child mut Child,
    deadline: Deadline,
    poll: Duration,
}

impl<'child> Frontier for Polling<'child> {
    type Reached = Result<Waited, DispatchFailure>;

    fn stepped(self) -> Walked<Polling<'child>, Result<Waited, DispatchFailure>> {
        let Polling { child, deadline, poll } = self;
        match (deadline.due(Wall::now()), child.try_wait()) {
            (Due::Passed, _) => Walked::Reached(Ok(Waited::Overdue)),
            (Due::Pending, Ok(Some(status))) => Walked::Reached(Ok(Waited::Exited(status))),
            (Due::Pending, Ok(None)) => {
                thread::sleep(poll);
                Walked::Going(Polling { child, deadline, poll })
            }
            (Due::Pending, Err(failure)) => Walked::Reached(Err(DispatchFailure::Collect(failure))),
        }
    }
}

impl SystemShell {
    const POLL: Duration = Duration::from_millis(50);
    const KILL: &'static str = "kill";
    const SIGNAL: [&'static str; 2] = ["-KILL", "--"];
    const CURRENT: &'static str = "PWD";

    fn launched(call: &Call) -> Result<Launched, DispatchFailure> {
        match call.output() {
            Output::Captured => SystemShell::started(call, [Stdio::piped(), Stdio::piped()]).map(Launched::Running),
            Output::Inherited => {
                SystemShell::started(call, [Stdio::inherit(), Stdio::inherit()]).map(Launched::Running)
            }
            Output::Detached => SystemShell::detached(call).map(Launched::Detached),
        }
    }

    fn command(call: &Call) -> Command {
        let mut command = Command::new(call.program());
        command
            .args(call.arguments())
            .current_dir(call.directory())
            .env(SystemShell::CURRENT, call.directory().as_os_str())
            .process_group(0);
        command
    }

    fn detached(call: &Call) -> Result<Ran, DispatchFailure> {
        let child = SystemShell::command(call)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(DispatchFailure::Spawn)?;
        Ok(Ran::Succeeded(Printed::new(child.id().to_string())))
    }

    fn started(call: &Call, [stdout, stderr]: [Stdio; 2]) -> Result<Running, DispatchFailure> {
        let input = call.input().map_or_else(Stdio::null, |_fed| Stdio::piped());
        let mut child = SystemShell::command(call)
            .stdin(input)
            .stdout(stdout)
            .stderr(stderr)
            .spawn()
            .map_err(DispatchFailure::Spawn)?;
        call.input()
            .zip(child.stdin.take())
            .into_iter()
            .for_each(|(fed, stdin)| SystemShell::fed(fed.to_owned(), stdin));
        let reading = child.stdout.take().map(SystemShell::read);
        let complaining = child.stderr.take().map(SystemShell::read);
        Ok(Running { child, deadline: Deadline::after(Wall::now(), call.timeout()), reading, complaining })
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
        match SystemShell::waited(&mut running.child, running.deadline, SystemShell::POLL)? {
            Waited::Exited(status) => {
                let printed = Printed::new(SystemShell::collected(running.reading.take())?);
                let complained = Complained::new(SystemShell::collected(running.complaining.take())?);
                Ok(if status.success() { Ran::Succeeded(printed) } else { Ran::Failed(printed, complained) })
            }
            Waited::Overdue => Ok(Ran::Overdue),
        }
    }

    fn waited(child: &mut Child, deadline: Deadline, poll: Duration) -> Result<Waited, DispatchFailure> {
        Walk::walked(Polling { child, deadline, poll })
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
    const REAP: Duration = Duration::from_millis(5);

    fn slain(child: &Child) -> io::Result<ExitStatus> {
        Command::new(SystemShell::KILL)
            .args(SystemShell::SIGNAL)
            .arg(format!("-{}", child.id()))
            .stderr(Stdio::null())
            .status()
    }

    fn alive(&mut self) -> Option<&mut Child> {
        match self.child.try_wait() {
            Ok(None) => Some(&mut self.child),
            Ok(Some(_exited)) => None,
            Err(_unknown) => None,
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let deadline = Deadline::after(Wall::now(), Running::REAPING);
        let signalled =
            self.alive().and_then(|child| Running::slain(child).ignoring(Ignored::Unsignalled).map(|_sent| child));
        signalled.map_or_default(|child| {
            SystemShell::waited(child, deadline, Running::REAP).ignoring(Ignored::Unreaped);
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
        SystemShell::awaited(fan.inner().iter().map(SystemShell::launched).collect())
    }
}
