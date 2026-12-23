use design_ports::{Agent, Label, Versioned};
use file_ports::{Location, Text};
use gh_ports::CommitSha;
use grammar::Grammar;

#[test]
fn the_reconcile_agent_lists_itself_as_the_property_list_launchctl_loads() {
    let agent = Agent::reconciling(Location::from("/w"), Location::from("/usr/bin:/bin"));
    let listed = agent
        .map_err(|unread| unread.to_string())
        .and_then(|read| read.listed().map(|plist| plist.to_string()).map_err(|unlisted| unlisted.to_string()));
    let held = |fragment: &str| listed.as_ref().map(|shown| shown.contains(fragment)).map_err(ToString::to_string);
    assert_eq!(held("<key>Label</key>\n\t<string>design.reconcile</string>"), Ok(true));
    assert_eq!(held("<key>StartInterval</key>\n\t<integer>60</integer>"), Ok(true));
    assert_eq!(held("<key>WorkingDirectory</key>\n\t<string>/w</string>"), Ok(true));
    assert_eq!(held("<key>PATH</key>\n\t\t<string>/usr/bin:/bin</string>"), Ok(true));
    assert_eq!(held("<string>/usr/bin/env</string>\n\t\t<string>design</string>"), Ok(true));
    assert_eq!(held("<string>--workspace</string>\n\t\t<string>/w</string>\n\t\t<string>reconcile</string>"), Ok(true));
    assert_eq!(Label::Reconcile.to_string(), "design.reconcile");
}

#[test]
fn the_installed_head_is_the_commit_sha_design_version_printed_on_its_first_line() {
    let hexed = |spelled: &str| spelled.parse::<CommitSha>().map_err(|unhexed| unhexed.to_string());
    let read = |printed: &str, sha: &str| {
        let installed = Versioned::parsed(&Text::from(printed)).map_err(|unversioned| unversioned.to_string());
        let wanted = hexed(sha)?;
        installed.map(|read| read == Versioned::new(wanted))
    };
    let [head, other] = ["0123456789abcdef0123456789abcdef01234567", "89abcdef0123456789abcdef0123456789abcdef"];
    assert_eq!(read(&format!("{head}\n"), head), Ok(true));
    assert_eq!(read(&format!("{head}\nand more\n"), head), Ok(true));
    assert_eq!(read(&format!("{head}\n"), other), Ok(false));
    assert_eq!(read("", head), Err(String::from("design version printed nothing")));
    assert_eq!(read("not a sha\n", head), Err(String::from("design version printed no commit sha")));
}
