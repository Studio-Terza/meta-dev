use std::process::ExitCode;

use design_ports::Agent;
use file_ports::Location;
use test_failure::Failed;

#[test]
fn the_jobs_are_the_property_lists_launchctl_loads() -> Result<ExitCode, Failed> {
    let folder = Location::from("agents");
    let path = || Location::from("bin:other");
    let agents = [
        Agent::installing(&"o/r".parse()?, path()),
        Agent::clearing(&Location::from("work"), &Location::from("main"), path()),
        Agent::ending(&Location::from("/tmp/harness"), path()),
    ];
    let shown = agents.iter().map(|agent| Ok(format!("{}\n{}\n", agent.file(&folder).display(), agent.listed()?)));
    let jobs = shown.collect::<Result<String, Failed>>()?;
    test_failure::Golden::read("tests/agents.txt")?.checked(format!("{jobs}{}\n", Agent::retired(&folder).display()))
}
