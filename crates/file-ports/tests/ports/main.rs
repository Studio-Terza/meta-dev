use std::ffi::OsString;
use std::process::ExitCode;
use std::time::SystemTime;
use test_failure::{Failed, Passed};

use file_ports::{Bytes, Disk, FileFailure, Files, Kind, Line, Location, Naming, Renaming, Size, Text};

struct Checks;

impl Checks {
    fn refused<Value>(at: &Location, why: &str, tried: Result<Value, FileFailure>) -> Result<ExitCode, Failed> {
        let told = tried.map(|_done| String::new()).map_err(|failure| failure.to_string());
        Passed::equal(&told, &Err(format!("{}: {why}", at.display())))
    }

    fn kept(files: &impl Files, root: &Location) -> Result<ExitCode, Failed> {
        let at = |name: &str| root.join(name);
        files.write(&at("note.txt"), Bytes::from("written"))?;
        assert_eq!(files.read(&at("note.txt"))?, Bytes::from("written"));
        assert_eq!(files.read_text(&at("note.txt"))?.to_string(), "written");
        files.create_directories(&at("outer/inner"))?;
        files.write(&at("outer/inner/b.txt"), Bytes::from("b"))?;
        files.write(&at("outer/a.txt"), Bytes::from("a"))?;
        assert_eq!(files.kind(&at("outer/inner"))?, Kind::Directory);
        let mut entries = files.entries(&at("outer"))?;
        entries.sort();
        assert_eq!(entries, vec![at("outer/a.txt"), at("outer/inner")]);
        let (absent, inside, binary) = (at("absent.txt"), at("absent/inside.txt"), at("binary"));
        files.write(&binary, Bytes::new(vec![0xff, 0xfe]))?;
        files.write(&at("blocker"), Bytes::from(""))?;
        files.write(&at("here.txt"), Bytes::from("here"))?;
        let (missing, blocked) = ("No such file or directory (os error 2)", at("blocker/inner"));
        Passed::all([
            Checks::refused(&at("outer"), "Is a directory (os error 21)", files.read(&at("outer"))),
            Checks::refused(&absent, missing, files.read(&absent)),
            Checks::refused(&absent, missing, files.read_text(&absent)),
            Checks::refused(&absent, missing, files.entries(&absent)),
            Checks::refused(&absent, missing, files.kind(&absent)),
            Checks::refused(&inside, missing, files.write(&inside, Bytes::from("x"))),
            Checks::refused(&binary, "stream did not contain valid UTF-8", files.read_text(&binary)),
            Checks::refused(&blocked, "Not a directory (os error 20)", files.create_directories(&blocked)),
            Passed::equal(&files.kind(&at("here.txt"))?, &Kind::File),
            Passed::equal(&files.touched(&absent)?, &None),
            Passed::equal(
                &files.touched(&at("here.txt"))?.map(|touched| touched > SystemTime::UNIX_EPOCH),
                &Some(true),
            ),
        ])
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
    let tops = ["/w/../ci", "./ci", "../ci", "ci/src"].map(|spelled| Location::from(spelled).top());
    let first = ["/", ".", "..", "ci"].map(|spelled| Some(Location::from(spelled)));
    Passed::all([
        Passed::equal(&path.parent(), &Some(Location::from("/w/crates/ci/src"))),
        Passed::equal(&Location::from("/").parent(), &None),
        Passed::equal(&tops, &first),
        Passed::equal(&Location::from("").top(), &None),
        Passed::equal(&winding.normalized(), &Location::from("/w/ci")),
        Passed::equal(&here.normalized(), &Location::from("ci")),
        Passed::equal(&path.strip_prefix(&base), &Some(Location::from("ci/src/mutants.rs"))),
        Passed::equal(&path.strip_prefix(&relative), &None),
        Passed::equal(&base.relative(&path), &Location::from("ci/src/mutants.rs")),
        Passed::equal(&base.relative(&here), &here),
        Passed::equal(&winding.display().to_string(), &String::from("/w/crates/../ci")),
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
    assert_eq!(
        torn.text().map_err(|unread| unread.to_string()),
        Err("invalid utf-8 sequence of 1 bytes from index 0".to_owned())
    );
}

#[test]
fn a_file_is_read_from_where_it_was_read_to_and_past_its_end_is_empty() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let path = Location::from(scratch.path()).join("grown.txt");
    Disk.write(&path, Bytes::from("0123456789"))?;
    let [last, beyond] = [7, 16].map(|at| Disk.read_from(&path, Size::new(at)));
    Passed::equal(&[last?, beyond?], &["789", ""].map(Bytes::from))
}
