use std::io::{self, Read};
use std::iter;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use newtype::Newtype;
use timer_ports::{Deadline, Elapsed, Wall};

use crate::{Call, Complained, DispatchFailure, Printed, Ran};

#[derive(Debug)]
pub struct SystemShell;

#[derive(Debug)]
struct Running {
    child: Child,
    deadline: Deadline,
    feeding: Option<JoinHandle<io::Result<()>>>,
    reading: Option<JoinHandle<io::Result<Printed>>>,
    complaining: Option<JoinHandle<io::Result<Printed>>>,
}

impl SystemShell {
    pub fn ran(call: &Call) -> Result<Ran, DispatchFailure> {
        Running::started(call).and_then(Running::ended).map_err(call.failed())
    }

    pub fn every(calls: &[Call]) -> Result<Vec<Ran>, DispatchFailure> {
        let started: Vec<io::Result<Running>> = calls.iter().map(Running::started).collect();
        let awaited = started.into_iter().zip(calls);
        let ended: Vec<Result<Ran, DispatchFailure>> =
            awaited.map(|(running, call)| running.and_then(Running::ended).map_err(call.failed())).collect();
        ended.into_iter().collect()
    }
}

impl Running {
    const KILL: &'static str = "kill";
    const SIGNAL: [&'static str; 2] = ["-KILL", "--"];
    const POLL: Duration = Duration::from_millis(10);
    const PANICKED: &'static str = "a thread exchanging input and output with the program ended abnormally";

    fn started(call: &Call) -> io::Result<Running> {
        let [stdout, stderr] = call.streams();
        let mut child = call.command().stdin(call.input()).stdout(stdout).stderr(stderr).spawn()?;
        let feeding = child.stdin.take().map(|stdin| call.feed(stdin));
        let reading = child.stdout.take().map(Running::read);
        let complaining = child.stderr.take().map(Running::read);
        Ok(Running { child, deadline: call.deadline(Wall::now()), feeding, reading, complaining })
    }

    fn read(mut stream: impl Read + Send + 'static) -> JoinHandle<io::Result<Printed>> {
        thread::spawn(move || {
            let mut text = String::new();
            stream.read_to_string(&mut text).map(|_read| Printed::new(text))
        })
    }

    fn ended(mut self) -> io::Result<Ran> {
        let Some(status) = self.waited()? else { return self.slain() };
        Running::joined(self.feeding)?;
        let printed = Running::joined(self.reading)?;
        let complained = Complained::from(Running::joined(self.complaining)?);
        Ok(if status.success() { Ran::Succeeded(printed) } else { Ran::Failed(printed, complained) })
    }

    fn waited(&mut self) -> io::Result<Option<ExitStatus>> {
        let clock = iter::successors(Some(Wall::now()), |_before| Some(Wall::now()));
        let mut slices = clock.map_while(|now| self.deadline.slice(now, Elapsed::from(Running::POLL)));
        let ended = slices.find_map(|left| {
            let polled = self.child.try_wait().transpose();
            if polled.is_none() {
                thread::sleep(Duration::from(left));
            }
            polled
        });
        ended.transpose()
    }

    fn slain(mut self) -> io::Result<Ran> {
        let group = format!("-{}", self.child.id());
        Command::new(Running::KILL).args(Running::SIGNAL).arg(group).stderr(Stdio::null()).status()?;
        self.child.wait()?;
        Ok(Ran::Overdue)
    }

    fn joined<Told: Default>(thread: Option<JoinHandle<io::Result<Told>>>) -> io::Result<Told> {
        let told = thread.map(|running| running.join().map_err(|_panicked| io::Error::other(Running::PANICKED)));
        Ok(told.transpose()?.transpose()?.unwrap_or_default())
    }
}
