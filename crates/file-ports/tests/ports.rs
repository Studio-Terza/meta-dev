use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::os::unix::fs::symlink;
use std::time::{Duration, SystemTime};
use test_failure::{Drawn, Failed, Passed};

use file_ports::{
    Bytes, Disk, FileFailure, Files, Fit, Held, Kind, Location, LockFailure, Moment, Naming, Part, Pattern, Renaming,
    Rooting, Sight, Size, Text,
};
use json_ports::Json;
use scratch_ports::Scratch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Met {
    Done,
    Missing,
    Failed,
}

impl<Value> From<&Result<Value, FileFailure>> for Met {
    fn from(result: &Result<Value, FileFailure>) -> Met {
        match result {
            Ok(_) => Met::Done,
            Err(FileFailure::Missing(_)) => Met::Missing,
            Err(FileFailure::Failed(_)) => Met::Failed,
        }
    }
}

#[test]
fn disk_keeps_the_contract_and_answers_path_by_path() -> Result<Passed, Failed> {
    let scratch = Scratch::made()?;
    let at = |name: &str| scratch.root().join(name);
    let note = Disk.write(&at("note.txt"), Bytes::from("written"))?;
    assert_ne!(Disk.write(&at("note.txt"), Bytes::from("longer than before"))?, note);
    assert_eq!(Disk.write(&at("note.txt"), Bytes::from("written"))?, note);
    assert_eq!(Disk.size(&at("note.txt"))?, Size::new(7));
    assert_eq!(Disk.read(&at("note.txt"))?, Bytes::from("written"));
    assert_eq!(Disk.read_text(&at("note.txt"))?, Text::from("written"));
    Disk.append(&at("log.txt"), &Bytes::from("one "))?;
    Disk.append(&at("log.txt"), &Bytes::from("two"))?;
    assert_eq!(Disk.read_text(&at("log.txt"))?, Text::new("one two".to_owned()));
    Disk.write(&at("from.txt"), Bytes::from("copied"))?;
    Disk.copy(&at("from.txt"), &at("to.txt"))?;
    assert_eq!(Disk.read_text(&at("to.txt"))?, Text::new("copied".to_owned()));
    Disk.create_directories(&at("outer/inner"))?;
    Disk.write(&at("outer/inner/b.txt"), Bytes::from("b"))?;
    Disk.write(&at("outer/a.txt"), Bytes::from("a"))?;
    assert_eq!(Disk.kind(&at("outer/inner")), Kind::Directory);
    let mut entries = Disk.entries(&at("outer"))?;
    entries.sort();
    assert_eq!(entries, vec![at("outer/a.txt"), at("outer/inner")]);
    assert_eq!(Disk.canonical(&at("outer/./inner/../a.txt"))?, Disk.canonical(&at("outer/a.txt"))?);
    assert_eq!(Met::from(&Disk.read(&at("outer"))), Met::Failed);
    let binary = Disk.write(&at("binary"), Bytes::new(vec![0xff, 0xfe]));
    assert_eq!(Met::from(&binary.and_then(|_filed| Disk.read_text(&at("binary")))), Met::Failed);
    let blocker = Disk.write(&at("blocker"), Bytes::from(""));
    assert_eq!(Met::from(&blocker.and_then(|_filed| Disk.create_directories(&at("blocker/inner")))), Met::Failed);
    Disk.write(&at("here.txt"), Bytes::from("here"))?;
    assert_eq!(Disk.kind(&at("here.txt")), Kind::File);
    Passed::equal(&Disk.canonical(&at("here.txt"))?.name(Naming::Whole), &Some(Location::from("here.txt")))
}

#[test]
fn disk_misses_every_question_about_an_absent_file() -> Result<Passed, Failed> {
    let scratch = Scratch::made()?;
    let at = |name: &str| scratch.root().join(name);
    let absent = at("absent.txt");
    let missing = [
        Met::from(&Disk.read(&absent)),
        Met::from(&Disk.read_text(&absent)),
        Met::from(&Disk.entries(&absent)),
        Met::from(&Disk.canonical(&absent)),
        Met::from(&Disk.size(&absent)),
        Met::from(&Disk.copy(&absent, &at("copy.txt"))),
        Met::from(&Disk.write(&at("absent/inside.txt"), Bytes::from("x"))),
    ];
    Passed::equal(&(missing, Disk.kind(&absent)), &([Met::Missing; 7], Kind::Missing))
}

#[test]
fn disk_names_a_link() -> Result<Passed, Failed> {
    let scratch = Scratch::made()?;
    let target = scratch.root().join("target.txt");
    Disk.write(&target, Bytes::from("t"))?;
    let link = scratch.root().join("link");
    symlink(&target, &link)?;
    Passed::equal(&Disk.kind(&link), &Kind::Link)
}

#[test]
fn every_rendered_value_reads_back_as_it_was_rendered() -> Result<Passed, Failed> {
    Passed::parsed(&Drawn::of("(?s).{0,40}").mapped(Text::new))
}

#[test]
fn a_location_names_its_parts_its_parents_and_what_it_is_under() -> Result<Passed, Failed> {
    let path = Location::from("/w/crates/ci/src/mutants.rs");
    let base = Location::from("/w/crates");
    let relative = Location::from("crates/ci");
    let winding = Location::from("/w/crates/../ci");
    let here = Location::from("./crates/../ci");
    let parts: Vec<Part> = here.components().collect();
    let ancestors: Vec<Location> = base.ancestors().collect();
    let named = |name: &str| Part::Named(Location::from(name));
    Passed::all([
        Passed::equal(&path.parent(), &Some(Location::from("/w/crates/ci/src"))),
        Passed::equal(&Location::from("/").parent(), &None),
        Passed::equal(path.to_string().as_str(), "/w/crates/ci/src/mutants.rs"),
        Passed::equal(&parts, &vec![Part::Current, named("crates"), Part::Up, named("ci")]),
        Passed::equal(&winding.normalized().to_string(), &String::from("/w/ci")),
        Passed::equal(&here.normalized().to_string(), &String::from("ci")),
        Passed::equal(&winding.components().collect::<Location>().to_string(), &String::from("/w/crates/../ci")),
        Passed::equal(&ancestors, &["/w/crates", "/w", "/"].map(Location::from).to_vec()),
        Passed::equal(
            &path.strip_prefix(&base).map(|inside| inside.to_string()).map_err(|outside| outside.to_string()),
            &Ok(String::from("ci/src/mutants.rs")),
        ),
        Passed::equal(&path.strip_prefix(&relative).is_err(), &true),
        Passed::equal(&path.rooting(), &Rooting::Absolute),
        Passed::equal(&relative.rooting(), &Rooting::Relative),
    ])
}

#[test]
fn a_pattern_fits_a_path_part_by_part_and_a_star_stands_for_any_run_of_letters() -> Result<Passed, Failed> {
    let fit = |pattern: &str, path: &str| {
        Json::read::<Pattern>(&Text::told(&format_args!("\"{pattern}\"")))
            .map(|read| read.fit(&Location::from(path)) == Fit::Whole)
            .map_err(|unread| unread.to_string())
    };
    let fitting = [("crates/*", "crates/ci"), ("./app", "app"), ("store-*s", "store-ports"), ("a*b*", "aab")];
    let broken = [("crates/*", "crates"), ("crates/*", "crates/ci/src"), ("store-*", "stores"), ("app", "apps")];
    Passed::all([
        Passed::equal(&fitting.map(|(pattern, path)| fit(pattern, path)), &[true; 4].map(Ok)),
        Passed::equal(&broken.map(|(pattern, path)| fit(pattern, path)), &[false; 4].map(Ok)),
    ])
}

#[test]
fn a_location_is_dotted_when_its_last_part_starts_with_a_dot() {
    let seen = ["src/.hidden", ".git/HEAD", "a.rs", ".."].map(|path| Sight::from(&Location::from(path)));
    assert_eq!(seen, [Sight::Dotted, Sight::Plain, Sight::Plain, Sight::Plain]);
}

#[test]
fn a_text_gives_the_segments_of_a_path_and_the_identifier_a_package_is_named_by_in_code() -> Result<Passed, Failed> {
    Passed::all([
        Passed::equal(&Text::segments(&Text::from("std::process")), &["std", "process"].map(Text::from).to_vec()),
        Passed::equal(&Text::segments(&Text::from("git")), &vec![Text::from("git")]),
        Passed::equal(&Text::identifier(&Text::from("file-ports")), &Text::from("file_ports")),
    ])
}

#[test]
fn a_location_is_named_and_renamed_by_the_pieces_of_its_last_part() -> Result<Passed, Failed> {
    let path = Location::from(String::from("/w/crates/ci/src/mutants.rs"));
    let named = |naming| path.name(naming).map(|part| part.to_string());
    let renamed = |renaming: fn(Text) -> Renaming, said: &str| path.renamed(&renaming(Text::from(said))).to_string();
    Passed::all([
        Passed::equal(&named(Naming::Whole), &Some(String::from("mutants.rs"))),
        Passed::equal(&named(Naming::Stem), &Some(String::from("mutants"))),
        Passed::equal(&named(Naming::Extension), &Some(String::from("rs"))),
        Passed::equal(&renamed(Renaming::Extension, "json"), &String::from("/w/crates/ci/src/mutants.json")),
        Passed::equal(&renamed(Renaming::AddedExtension, "bak"), &String::from("/w/crates/ci/src/mutants.rs.bak")),
        Passed::equal(&renamed(Renaming::Suffix, "-old"), &String::from("/w/crates/ci/src/mutants.rs-old")),
        Passed::equal(&Location::from(OsString::from("/w")), &Location::from("/w")),
        Passed::equal(&Size::from(&Bytes::from("abcd")), &Size::new(4)),
    ])
}

#[test]
fn a_failure_says_what_its_error_says_and_only_an_absent_file_is_missing() {
    let kinds = [io::ErrorKind::NotFound, io::ErrorKind::PermissionDenied];
    let failures = kinds.map(|kind| FileFailure::from(io::Error::from(kind)));
    assert_eq!(failures.each_ref().map(ToString::to_string), kinds.map(|kind| io::Error::from(kind).to_string()));
    assert!(matches!(failures, [FileFailure::Missing(_), FileFailure::Failed(_)]));
}

#[test]
fn held_gives_back_its_texts_and_takes_nothing() -> Result<Passed, Failed> {
    let path = &Location::from("a.txt");
    let empty = Held::default();
    assert!(matches!(empty.read(path), Err(FileFailure::Missing(_))));
    assert!(matches!(empty.read_text(path), Err(FileFailure::Missing(_))));
    assert!(matches!(empty.read_from(path, Size::new(0)), Err(FileFailure::Missing(_))));
    assert!(matches!(empty.tail(path, Size::new(0)), Err(FileFailure::Missing(_))));
    assert!(matches!(empty.write(path, Bytes::from("a")), Err(FileFailure::Missing(_))));
    assert!(matches!(empty.append(path, &Bytes::from("a")), Err(FileFailure::Missing(_))));
    assert!(matches!(empty.create_directories(path), Err(FileFailure::Missing(_))));
    assert!(matches!(empty.copy(path, path), Err(FileFailure::Missing(_))));
    assert!(matches!(empty.entries(path), Err(FileFailure::Missing(_))));
    assert!(matches!(empty.canonical(path), Err(FileFailure::Missing(_))));
    assert!(matches!(empty.size(path), Err(FileFailure::Missing(_))));
    assert!(matches!(empty.stamps(path), Err(FileFailure::Missing(_))));
    assert!(matches!(empty.retouch(path, Moment::from(SystemTime::UNIX_EPOCH)), Err(FileFailure::Missing(_))));
    assert!(matches!(empty.remove(path), Err(FileFailure::Missing(_))));
    assert!(matches!(empty.lock(path), Err(LockFailure::Failed(FileFailure::Missing(_)))));
    assert_eq!(empty.kind(path), Kind::Missing);
    let held = Held::from(BTreeMap::from([(path.clone(), Text::from("kept"))]));
    Passed::equal(
        &(held.read_text(path)?, held.read(path)?, held.kind(path)),
        &(Text::from("kept"), Bytes::from("kept"), Kind::File),
    )
}

#[test]
fn held_lists_the_directories_its_paths_lie_in() -> Result<Passed, Failed> {
    let paths = ["work/./a.txt", "work/in/b.txt", "work/in/c.txt", "aside/d.txt"].map(Location::from);
    let held = Held::from(paths.map(|path| (path, Text::default())).into_iter().collect::<BTreeMap<_, _>>());
    let [work, inner, file] = ["work", "aside/../work/in", "work/a.txt"].map(Location::from);
    let kinds = [&work, &inner, &file].map(|path| held.kind(path));
    Passed::all([
        Passed::equal(&held.entries(&work)?, &["work/a.txt", "work/in"].map(Location::from).to_vec()),
        Passed::equal(&kinds, &[Kind::Directory, Kind::Directory, Kind::File]),
        Passed::equal(&held.canonical(&inner)?, &Location::from("work/in")),
        Passed::equal(&Met::from(&held.entries(&file)), &Met::Missing),
    ])
}

#[test]
fn disk_removes_a_file_a_link_or_a_whole_tree_and_misses_an_absent_one() -> Result<Passed, Failed> {
    let scratch = Scratch::made()?;
    let at = |name: &str| scratch.root().join(name);
    Disk.create_directories(&at("tree/inner"))?;
    Disk.write(&at("tree/inner/leaf.txt"), Bytes::from("leaf"))?;
    Disk.write(&at("file.txt"), Bytes::from("file"))?;
    symlink(at("tree"), at("link"))?;
    let removed = ["link", "tree", "file.txt", "absent.txt"].map(|name| Met::from(&Disk.remove(&at(name))));
    let left = ["link", "tree", "file.txt"].map(|name| Disk.kind(&at(name)));
    Passed::equal(
        &(removed, left, Disk.entries(&scratch.root())?),
        &([Met::Done, Met::Done, Met::Done, Met::Missing], [Kind::Missing; 3], Vec::new()),
    )
}

#[test]
fn disk_retouches_a_file_to_the_time_given_and_keeps_its_size() -> Result<Passed, Failed> {
    let scratch = Scratch::made()?;
    let written = scratch.root().join("aged.txt");
    let filed = Disk.write(&written, Bytes::from("aged"))?;
    let then = Moment::from(SystemTime::UNIX_EPOCH + Duration::from_hours(24));
    let retouched = Disk.retouch(&written, then)?;
    let absent = Met::from(&Disk.retouch(&scratch.root().join("absent.txt"), then));
    Passed::equal(&(retouched, Disk.stamps(&written)?.touched, absent), &(filed, then, Met::Missing))
}

#[test]
fn disk_lets_one_holder_lock_a_file_at_a_time_and_keeps_its_bytes() -> Result<Passed, Failed> {
    let scratch = Scratch::made()?;
    let path = scratch.root().join("held.lock");
    Disk.write(&path, Bytes::from("kept"))?;
    let first = Disk.lock(&path)?;
    let second = matches!(Disk.lock(&path), Err(LockFailure::Taken));
    let unlocked = first.unlock()?;
    let third = Disk.lock(&path)?;
    let unopened = Disk.lock(&scratch.root().join("absent/held.lock"));
    let fresh =
        Disk.lock(&scratch.root().join("fresh.lock")).map(|_locked| Disk.kind(&scratch.root().join("fresh.lock")));
    Passed::all([
        Passed::equal(&(second, unlocked == third.unlock()?), &(true, true)),
        Passed::equal(&Disk.read_text(&path)?, &Text::new("kept".to_owned())),
        Passed::equal(&matches!(unopened, Err(LockFailure::Failed(FileFailure::Missing(_)))), &true),
        Passed::equal(&fresh?, &Kind::File),
    ])
}

#[test]
fn disk_stamps_each_file_with_the_time_it_was_written_and_misses_an_absent_one() -> Result<Passed, Failed> {
    let scratch = Scratch::made()?;
    let written = scratch.root().join("stamped.txt");
    Disk.write(&written, Bytes::from("now"))?;
    let stamps = Disk.stamps(&written)?;
    let absent = Met::from(&Disk.stamps(&scratch.root().join("absent.txt")));
    let after = Moment::from(SystemTime::UNIX_EPOCH + Duration::from_hours(490_896));
    let dated = [stamps.born, stamps.touched].map(|moment| moment > after);
    Passed::equal(&(dated, absent), &([true, true], Met::Missing))
}

#[test]
fn read_from_returns_the_bytes_after_the_offset() -> Result<Passed, Failed> {
    let scratch = Scratch::made()?;
    let path = scratch.root().join("tail.txt");
    Disk.write(&path, Bytes::from("0123456789"))?;
    let tails = (0..16).map(|at| Disk.read_from(&path, Size::new(at)));
    let wanted: Vec<Bytes> = (0..16_usize).map(|at| Bytes::from("0123456789".get(at..).unwrap_or_default())).collect();
    Passed::equal(&tails.collect::<Result<Vec<Bytes>, FileFailure>>()?, &wanted)
}

#[test]
fn tail_returns_the_last_bytes_with_the_stamps_and_misses_an_absent_file() -> Result<Passed, Failed> {
    let scratch = Scratch::made()?;
    let path = scratch.root().join("tail.txt");
    Disk.write(&path, Bytes::from("0123456789"))?;
    let tailed = |length: u64| Disk.tail(&path, Size::new(length));
    let [short, whole, long] = [tailed(3)?, tailed(10)?, tailed(16)?].map(|trailing| trailing.bytes);
    let stamps = tailed(0)?.stamps;
    let absent = Met::from(&Disk.tail(&scratch.root().join("absent.txt"), Size::new(1)));
    Passed::all([
        Passed::equal(&[short, whole, long], &["789", "0123456789", "0123456789"].map(Bytes::from)),
        Passed::equal(&(stamps, absent), &(Disk.stamps(&path)?, Met::Missing)),
    ])
}
