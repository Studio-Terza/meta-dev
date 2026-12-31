use std::ffi::OsString;
use std::process::ExitCode;
use test_failure::{Failed, Passed};

use file_ports::{Bytes, Disk, FileFailure, Files, Kind, Line, Location, Naming, Renaming, Root, Size, Text};

struct Checks;

impl Checks {
    fn named<Value>(result: &Result<Value, FileFailure>) -> String {
        match result {
            Ok(_) => "ok".to_owned(),
            Err(FileFailure::Missing(_)) => "missing".to_owned(),
            Err(FileFailure::Failed(_)) => "failed".to_owned(),
        }
    }

    fn kept(files: &impl Files, root: &Location) -> Result<ExitCode, Failed> {
        let at = |name: &str| root.join(name);
        files.write(&at("note.txt"), Bytes::from("written"))?;
        assert_eq!(files.read(&at("note.txt"))?, Bytes::from("written"));
        assert_eq!(files.read_text(&at("note.txt"))?.to_string(), "written");
        files.create_directories(&at("outer/inner"))?;
        files.write(&at("outer/inner/b.txt"), Bytes::from("b"))?;
        files.write(&at("outer/a.txt"), Bytes::from("a"))?;
        assert_eq!(files.kind(&at("outer/inner")), Kind::Directory);
        let mut entries = files.entries(&at("outer"))?;
        entries.sort();
        assert_eq!(entries, vec![at("outer/a.txt"), at("outer/inner")]);
        assert_eq!(Checks::named(&files.read(&at("outer"))), "failed");
        let absent = at("absent.txt");
        let missing = [
            Checks::named(&files.read(&absent)),
            Checks::named(&files.read_text(&absent)),
            Checks::named(&files.entries(&absent)),
            Checks::named(&files.write(&at("absent/inside.txt"), Bytes::from("x"))),
        ];
        assert_eq!(missing, ["missing"; 4]);
        assert_eq!(files.kind(&absent), Kind::Missing);
        let binary = files.write(&at("binary"), Bytes::new(vec![0xff, 0xfe]));
        assert_eq!(Checks::named(&binary.and_then(|_filed| files.read_text(&at("binary")))), "failed");
        let blocker = files.write(&at("blocker"), Bytes::from(""));
        assert_eq!(Checks::named(&blocker.and_then(|_filed| files.create_directories(&at("blocker/inner")))), "failed");
        files.write(&at("here.txt"), Bytes::from("here"))?;
        Passed::equal(&files.kind(&at("here.txt")), &Kind::File)
    }
}

#[test]
fn disk_keeps_the_contract_and_answers_path_by_path() -> Result<ExitCode, Failed> {
    let disk = tempfile::tempdir()?;
    Checks::kept(&Disk, &Location::from(disk.path()))
}

#[test]
fn a_location_names_its_parts_its_parents_and_what_it_is_under() -> Result<ExitCode, Failed> {
    let path = Location::from("/w/crates/ci/src/mutants.rs");
    let base = Location::from("/w/crates");
    let relative = Location::from("crates/ci");
    let winding = Location::from("/w/crates/../ci");
    let here = Location::from("./crates/../ci");
    let parts: Vec<String> = here.components().map(|part| format!("{part:?}")).collect();
    Passed::all([
        Passed::equal(&path.parent(), &Some(Location::from("/w/crates/ci/src"))),
        Passed::equal(&Location::from("/").parent(), &None),
        Passed::equal(&parts.join(" "), &String::from("Current Named(\"crates\") Up Named(\"ci\")")),
        Passed::equal(&winding.normalized(), &Location::from("/w/ci")),
        Passed::equal(&here.normalized(), &Location::from("ci")),
        Passed::equal(&winding.components().collect::<Location>(), &winding),
        Passed::equal(&path.strip_prefix(&base)?, &Location::from("ci/src/mutants.rs")),
        Passed::equal(&path.strip_prefix(&relative).is_err(), &true),
        Passed::equal(&winding.display().to_string(), &String::from("/w/crates/../ci")),
    ])
}

#[test]
fn a_root_places_what_is_below_it_and_says_where_a_path_lies_from_it() -> Result<ExitCode, Failed> {
    let root = Root::from(Location::from("/w"));
    let crates = root.below(&Location::from("crates"));
    let placed = crates.joined(&Location::from("ci/src"));
    let elsewhere = Location::from("/elsewhere");
    Passed::all([
        Passed::equal(&Location::from(&root), &Location::from("/w")),
        Passed::equal(&placed, &Location::from("/w/crates/ci/src")),
        Passed::equal(&crates.relative(&placed), &Location::from("ci/src")),
        Passed::equal(&crates.relative(&elsewhere), &elsewhere),
    ])
}

#[test]
fn a_location_is_named_and_renamed_by_the_pieces_of_its_last_part() -> Result<ExitCode, Failed> {
    let path = Location::from(String::from("/w/crates/ci/src/mutants.rs"));
    let named = |naming| path.name(naming).map(|name| name.display().to_string());
    let [hidden, seen] = ["/w/.git", "/.w/crates"].map(Location::from);
    let renamed = |renaming| path.renamed(renaming).display().to_string();
    Passed::all([
        Passed::equal(&named(Naming::Whole), &Some(String::from("mutants.rs"))),
        Passed::equal(&named(Naming::Stem), &Some(String::from("mutants"))),
        Passed::equal(&named(Naming::Extension), &Some(String::from("rs"))),
        Passed::equal(&path.called(Naming::Stem), &Some(Text::new(String::from("mutants")))),
        Passed::equal(&path.called(Naming::Path), &Some(Text::new(String::from("/w/crates/ci/src/mutants.rs")))),
        Passed::equal(&[hidden.hidden(), seen.hidden()], &[Some(&hidden), None]),
        Passed::equal(&renamed(Renaming::Extension("json")), &String::from("/w/crates/ci/src/mutants.json")),
        Passed::equal(&renamed(Renaming::Suffix("-old")), &String::from("/w/crates/ci/src/mutants.rs-old")),
        Passed::equal(&Location::new(OsString::from("/w")).display().to_string(), &String::from("/w")),
        Passed::equal(&Location::from(OsString::from("/w")).display().to_string(), &String::from("/w")),
    ])
}

#[test]
fn a_part_of_a_path_is_shown_as_the_path_spells_it() {
    let shown = |path: &str| Location::from(path).components().map(|part| part.to_string()).collect::<Vec<String>>();
    assert_eq!(shown("/w/../ci"), ["/", "w", "..", "ci"]);
    assert_eq!(shown("./ci"), [".", "ci"]);
}

#[test]
fn a_size_shows_as_its_number_of_bytes() {
    assert_eq!(Size::new(494).to_string(), "494");
}

#[test]
fn a_line_shows_as_its_number_counted_from_one_after_the_text_before_it() {
    assert_eq!(
        ["", "one", "one\ntwo", "one\ntwo\n"].map(|before| Line::after(before).to_string()),
        ["1", "1", "2", "3"]
    );
}

#[test]
fn bytes_are_measured_cut_and_read_as_text_only_when_they_are_text() {
    let torn = Bytes::new(vec![0x82, 0xac, b'o', b'n', b'e', b'\n', b't', b'w']);
    let whole = Bytes::from("one\ntw");
    assert_eq!(whole.whole_lines(), Bytes::from("one\n"));
    assert_eq!(Bytes::from("two").whole_lines(), Bytes::default());
    assert_eq!([torn.size(), whole.size()], [8, 6].map(Size::new));
    assert_eq!(whole.to_string(), "one\ntw");
    assert_eq!(torn.to_string(), "\u{FFFD}\u{FFFD}one\ntw");
    assert_eq!(whole.text(), Ok(Text::new("one\ntw".to_owned())));
    assert_eq!(torn.legible(), Text::new("\u{FFFD}\u{FFFD}one\ntw".to_owned()));
    assert!(torn.text().is_err());
}

#[test]
fn a_file_is_read_from_where_it_was_read_to_and_past_its_end_is_empty() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let path = Location::from(scratch.path()).join("grown.txt");
    Disk.write(&path, Bytes::from("0123456789"))?;
    let [last, beyond] = [7, 16].map(|at| Disk.read_from(&path, Size::new(at)));
    Passed::equal(&[last?, beyond?], &["789", ""].map(Bytes::from))
}
