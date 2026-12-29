use design_ports::{Agent, Versioned};
use file_ports::{Location, Text};
use gh_ports::CommitSha;
use grammar::Grammar;

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

#[test]
fn the_reconcile_agent_lists_itself_as_the_property_list_launchctl_loads() {
    let agent = Agent::reconciling(Location::from("/w"), Location::from("/usr/bin:/bin"));
    let listed = agent.listed().map(|text: Text| text.read().to_owned()).map_err(|unlisted| unlisted.to_string());
    let held = |fragment: &str| listed.as_ref().map(|shown| shown.contains(fragment)).map_err(ToString::to_string);
    assert_eq!(held("<key>Label</key>\n\t<string>design.reconcile</string>"), Ok(true));
    assert_eq!(held("<key>StartInterval</key>\n\t<integer>60</integer>"), Ok(true));
    assert_eq!(held("<key>WorkingDirectory</key>\n\t<string>/w</string>"), Ok(true));
    assert_eq!(held("<key>PATH</key>\n\t\t<string>/usr/bin:/bin</string>"), Ok(true));
    assert_eq!(held("<string>/usr/bin/env</string>\n\t\t<string>design</string>"), Ok(true));
    assert_eq!(held("<string>--workspace</string>\n\t\t<string>/w</string>\n\t\t<string>reconcile</string>"), Ok(true));
    assert_eq!(Agent::LABEL, "design.reconcile");
}

#[test]
fn the_installed_head_is_the_commit_sha_design_version_printed_on_its_first_line() {
    let read = |printed: &str| Versioned::parsed(printed).map_err(|unversioned| unversioned.to_string());
    let head = HEAD.parse::<CommitSha>().map(Versioned::from).map_err(|unhexed| unhexed.to_string());
    assert_eq!(read(&format!("{HEAD}\n")), head);
    assert_eq!(read(&format!("{HEAD}\nand more\n")), head);
    assert_eq!(read(""), Err(String::from("design version printed nothing")));
    assert_eq!(read("not a sha\n"), Err(String::from("design version printed no commit sha")));
}
