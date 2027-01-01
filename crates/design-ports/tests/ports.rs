use std::process::ExitCode;

use design_ports::{Agent, Unlisted};
use file_ports::Location;
use machine::{Request, Write};
use recordings::Recordings;
use test_failure::Failed;

#[test]
fn the_jobs_are_the_property_lists_launchctl_loads() -> Result<ExitCode, Failed> {
    let [folder, path] = ["agents", "bin:other"].map(Location::from);
    let agents = [
        Agent::installing(&"o/r".parse()?, path.clone(), folder.clone()),
        Agent::clearing(&Location::from("work"), &Location::from("main"), path.clone(), folder.clone()),
        Agent::ending(&Location::from("/tmp/harness"), path, folder.clone()),
    ];
    let recordings = Recordings::new(Vec::new());
    let _written = agents.iter().map(Agent::written).collect::<Result<Vec<Write>, Unlisted>>()?.answer(&recordings);
    let _unloaded = agents.iter().map(Agent::unloaded).collect::<Vec<_>>().answer(&recordings);
    let _loaded = agents.iter().map(Agent::loaded).collect::<Vec<_>>().answer(&recordings);
    let _retired = Agent::retired(folder).answer(&recordings);
    test_failure::Golden::read("tests/agents.txt")?.checked(recordings.told())
}
