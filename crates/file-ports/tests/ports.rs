use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::os::unix::fs::symlink;
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use file_ports::{
    Bytes, Directory, Disk, FileFailure, Files, Fit, Held, Joint, Kind, Location, LockFailure, Moment, Naming, Part,
    Pattern, Renaming, Rooting, Sight, Size, Text,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Met {
    Done,
    Missing,
    Failed,
}

struct Folder;

impl<Value> From<&Result<Value, FileFailure>> for Met {
    fn from(result: &Result<Value, FileFailure>) -> Met {
        match result {
            Ok(_) => Met::Done,
            Err(FileFailure::Missing(_)) => Met::Missing,
            Err(FileFailure::Failed(_)) => Met::Failed,
        }
    }
}

impl Folder {
    fn emptied(root: &Location) -> Result<Directory, FileFailure> {
        match Disk.remove(root) {
            Ok(_) | Err(FileFailure::Missing(_)) => Disk.create_directories(root),
            Err(failed @ FileFailure::Failed(_)) => Err(failed),
        }
    }
}

#[test]
fn disk_keeps_the_contract_and_answers_path_by_path() -> Result<ExitCode, FileFailure> {
    let root = Location::from(env!("CARGO_TARGET_TMPDIR")).join("contract");
    Folder::emptied(&root)?;
    let at = |name: &str| root.join(name);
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
    assert_eq!(Disk.canonical(&at("here.txt"))?.name(Naming::Whole), Some(Location::from("here.txt")));
    Ok(ExitCode::SUCCESS)
}

#[test]
fn disk_misses_every_question_about_an_absent_file() -> Result<ExitCode, FileFailure> {
    let root = Location::from(env!("CARGO_TARGET_TMPDIR")).join("missing");
    Folder::emptied(&root)?;
    let absent = root.join("absent.txt");
    let missing = [
        Met::from(&Disk.read(&absent)),
        Met::from(&Disk.read_text(&absent)),
        Met::from(&Disk.entries(&absent)),
        Met::from(&Disk.canonical(&absent)),
        Met::from(&Disk.size(&absent)),
        Met::from(&Disk.copy(&absent, &root.join("copy.txt"))),
        Met::from(&Disk.write(&root.join("absent/inside.txt"), Bytes::from("x"))),
    ];
    assert_eq!((missing, Disk.kind(&absent)), ([Met::Missing; 7], Kind::Missing));
    Ok(ExitCode::SUCCESS)
}

#[test]
fn disk_names_a_link() -> Result<ExitCode, FileFailure> {
    let root = Location::from(env!("CARGO_TARGET_TMPDIR")).join("linked");
    Folder::emptied(&root)?;
    let [target, link] = ["target.txt", "link"].map(|name| root.join(name));
    Disk.write(&target, Bytes::from("t"))?;
    symlink(&target, &link)?;
    assert_eq!(Disk.kind(&link), Kind::Link);
    Ok(ExitCode::SUCCESS)
}

#[test]
fn every_rendered_text_reads_back_as_it_was_rendered() {
    let texts = ["", " ", "a line\nand another\n", "\"quoted\"\t\\", "naïve ₂ 雪"].map(Text::from);
    assert_eq!(texts.each_ref().map(|text| text.to_string().parse::<Text>()), texts.map(Ok));
}

#[test]
fn bytes_end_at_their_last_line_and_read_as_text_with_each_lost_run_marked() {
    let ended = ["one\ntwo\nthr", "one"].map(|bytes| Bytes::ended(&Bytes::from(bytes)));
    let torn = Bytes::new(vec![b'a', 0xff, b'b']);
    assert_eq!(ended, ["one\ntwo\n", ""].map(Bytes::from));
    assert_eq!([&torn, &Bytes::from("ab")].map(Text::mended), ["a\u{fffd}b", "ab"].map(Text::from));
    assert!(Text::try_from(&torn).is_err());
    assert!(Text::try_from(&Bytes::from("ab")).is_ok_and(|read| read == Text::from("ab")));
}

#[test]
fn a_joint_stands_between_the_parts_it_joins_and_is_found_in_the_whole() {
    let joined = [Joint::Listed, Joint::Lines].map(|joint| joint.joining(["a", "b"]));
    assert_eq!(joined, ["a, b", "a\nb\n"].map(Text::from));
    assert_eq!(Joint::Listed.within(&Text::from("a, b, c")), [", ", ", "].map(Text::from));
}

#[test]
fn a_location_names_its_parts_its_parents_and_what_it_is_under() {
    let path = Location::from("/w/crates/ci/src/mutants.rs");
    let base = Location::from("/w/crates");
    let relative = Location::from("crates/ci");
    let winding = Location::from("/w/crates/../ci");
    let here = Location::from("./crates/../ci");
    let named = |name: &str| Part::Named(Location::from(name));
    assert_eq!(path.parent(), Some(Location::from("/w/crates/ci/src")));
    assert_eq!(Location::from("/").parent(), None);
    assert_eq!(path.to_string(), "/w/crates/ci/src/mutants.rs");
    assert_eq!(here.components().collect::<Vec<Part>>(), [Part::Current, named("crates"), Part::Up, named("ci")]);
    assert_eq!(winding.normalized().to_string(), "/w/ci");
    assert_eq!(here.normalized().to_string(), "ci");
    assert_eq!(winding.components().collect::<Location>().to_string(), "/w/crates/../ci");
    assert_eq!(base.ancestors().collect::<Vec<Location>>(), ["/w/crates", "/w", "/"].map(Location::from));
    assert!(path.strip_prefix(&base).is_ok_and(|inside| inside == Location::from("ci/src/mutants.rs")));
    assert!(path.strip_prefix(&relative).is_err());
    assert_eq!([path, relative].map(|each| each.rooting()), [Rooting::Absolute, Rooting::Relative]);
}

#[test]
fn a_pattern_fits_a_path_part_by_part_and_a_star_stands_for_any_run_of_letters() {
    let fit = |[pattern, path]: [&str; 2]| Pattern::from(Location::from(pattern)).fit(&Location::from(path));
    let fitting = [["crates/*", "crates/ci"], ["./app", "app"], ["store-*s", "store-ports"], ["a*b*", "aab"]];
    let broken = [["crates/*", "crates"], ["crates/*", "crates/ci/src"], ["store-*", "stores"], ["app", "apps"]];
    assert_eq!((fitting.map(fit), broken.map(fit)), ([Fit::Whole; 4], [Fit::Broken; 4]));
}

#[test]
fn a_location_is_dotted_when_its_last_part_starts_with_a_dot() {
    let seen = ["src/.hidden", ".git/HEAD", "a.rs", ".."].map(|path| Sight::from(&Location::from(path)));
    assert_eq!(seen, [Sight::Dotted, Sight::Plain, Sight::Plain, Sight::Plain]);
}

#[test]
fn a_text_gives_the_segments_of_a_path_and_the_identifier_a_package_is_named_by_in_code() {
    assert_eq!(Text::segments(&Text::from("std::process")), ["std", "process"].map(Text::from));
    assert_eq!(Text::segments(&Text::from("git")), [Text::from("git")]);
    assert_eq!(Text::identifier(&Text::from("file-ports")), Text::from("file_ports"));
}

#[test]
fn a_location_is_named_and_renamed_by_the_pieces_of_its_last_part() {
    let path = Location::from(String::from("/w/crates/ci/src/mutants.rs"));
    let renamed = |renaming: fn(Text) -> Renaming, said: &str| path.renamed(&renaming(Text::from(said)));
    assert_eq!(path.name(Naming::Whole), Some(Location::from("mutants.rs")));
    assert_eq!(path.name(Naming::Stem), Some(Location::from("mutants")));
    assert_eq!(path.name(Naming::Extension), Some(Location::from("rs")));
    assert_eq!(renamed(Renaming::Extension, "json"), Location::from("/w/crates/ci/src/mutants.json"));
    assert_eq!(renamed(Renaming::AddedExtension, "bak"), Location::from("/w/crates/ci/src/mutants.rs.bak"));
    assert_eq!(renamed(Renaming::Suffix, "-old"), Location::from("/w/crates/ci/src/mutants.rs-old"));
    assert_eq!(Location::from(OsString::from("/w")), Location::from(&Text::from("/w")));
    assert_eq!(Size::from(&Bytes::from("abcd")), Size::new(4));
}

#[test]
fn a_failure_says_what_its_error_says_and_only_an_absent_file_is_missing() {
    let kinds = [io::ErrorKind::NotFound, io::ErrorKind::PermissionDenied];
    let failures = kinds.map(|kind| FileFailure::from(io::Error::from(kind)));
    assert_eq!(failures.each_ref().map(ToString::to_string), kinds.map(|kind| io::Error::from(kind).to_string()));
    assert!(matches!(failures, [FileFailure::Missing(_), FileFailure::Failed(_)]));
}

#[test]
fn held_gives_back_its_texts_and_takes_nothing() -> Result<ExitCode, FileFailure> {
    let path = &Location::from("a.txt");
    let empty = Held::default();
    let missing = [
        Met::from(&empty.read(path)),
        Met::from(&empty.read_text(path)),
        Met::from(&empty.read_from(path, Size::new(0))),
        Met::from(&empty.tail(path, Size::new(0))),
        Met::from(&empty.write(path, Bytes::from("a"))),
        Met::from(&empty.append(path, &Bytes::from("a"))),
        Met::from(&empty.create_directories(path)),
        Met::from(&empty.copy(path, path)),
        Met::from(&empty.entries(path)),
        Met::from(&empty.canonical(path)),
        Met::from(&empty.size(path)),
        Met::from(&empty.stamps(path)),
        Met::from(&empty.retouch(path, Moment::from(SystemTime::UNIX_EPOCH))),
        Met::from(&empty.remove(path)),
    ];
    assert_eq!(missing, [Met::Missing; 14]);
    assert!(matches!(empty.lock(path), Err(LockFailure::Failed(FileFailure::Missing(_)))));
    assert_eq!(empty.kind(path), Kind::Missing);
    let held = Held::from(BTreeMap::from([(path.clone(), Text::from("kept"))]));
    assert_eq!(held.read_text(path)?, Text::from("kept"));
    assert_eq!(held.read(path)?, Bytes::from("kept"));
    assert_eq!(held.kind(path), Kind::File);
    Ok(ExitCode::SUCCESS)
}

#[test]
fn held_lists_the_directories_its_paths_lie_in() -> Result<ExitCode, FileFailure> {
    let paths = ["work/./a.txt", "work/in/b.txt", "work/in/c.txt", "aside/d.txt"].map(Location::from);
    let held = Held::from(paths.map(|path| (path, Text::default())).into_iter().collect::<BTreeMap<_, _>>());
    let [work, inner, file] = ["work", "aside/../work/in", "work/a.txt"].map(Location::from);
    assert_eq!(held.entries(&work)?, ["work/a.txt", "work/in"].map(Location::from));
    assert_eq!([&work, &inner, &file].map(|path| held.kind(path)), [Kind::Directory, Kind::Directory, Kind::File]);
    assert_eq!(held.canonical(&inner)?, Location::from("work/in"));
    assert_eq!(Met::from(&held.entries(&file)), Met::Missing);
    Ok(ExitCode::SUCCESS)
}

#[test]
fn disk_removes_a_file_a_link_or_a_whole_tree_and_misses_an_absent_one() -> Result<ExitCode, FileFailure> {
    let root = Location::from(env!("CARGO_TARGET_TMPDIR")).join("removed");
    Folder::emptied(&root)?;
    let at = |name: &str| root.join(name);
    Disk.create_directories(&at("tree/inner"))?;
    Disk.write(&at("tree/inner/leaf.txt"), Bytes::from("leaf"))?;
    Disk.write(&at("file.txt"), Bytes::from("file"))?;
    symlink(at("tree"), at("link"))?;
    let removed = ["link", "tree", "file.txt", "absent.txt"].map(|name| Met::from(&Disk.remove(&at(name))));
    assert_eq!(removed, [Met::Done, Met::Done, Met::Done, Met::Missing]);
    assert_eq!(["link", "tree", "file.txt"].map(|name| Disk.kind(&at(name))), [Kind::Missing; 3]);
    assert_eq!(Disk.entries(&root)?, []);
    Ok(ExitCode::SUCCESS)
}

#[test]
fn disk_retouches_a_file_to_the_time_given_and_keeps_its_size() -> Result<ExitCode, FileFailure> {
    let root = Location::from(env!("CARGO_TARGET_TMPDIR")).join("retouched");
    Folder::emptied(&root)?;
    let written = root.join("aged.txt");
    let filed = Disk.write(&written, Bytes::from("aged"))?;
    let then = Moment::from(SystemTime::UNIX_EPOCH + Duration::from_hours(24));
    assert_eq!(Disk.retouch(&written, then)?, filed);
    assert_eq!(Disk.stamps(&written)?.touched, then);
    assert_eq!(Met::from(&Disk.retouch(&root.join("absent.txt"), then)), Met::Missing);
    Ok(ExitCode::SUCCESS)
}

#[test]
fn disk_lets_one_holder_lock_a_file_at_a_time_and_keeps_its_bytes() -> Result<ExitCode, LockFailure> {
    let root = Location::from(env!("CARGO_TARGET_TMPDIR")).join("locked");
    Folder::emptied(&root)?;
    let [path, absent, fresh] = ["held.lock", "absent/held.lock", "fresh.lock"].map(|name| root.join(name));
    Disk.write(&path, Bytes::from("kept"))?;
    let first = Disk.lock(&path)?;
    assert!(matches!(Disk.lock(&path), Err(LockFailure::Taken)));
    let unlocked = first.unlock()?;
    let third = Disk.lock(&path)?;
    assert_eq!(unlocked, third.unlock()?);
    assert!(matches!(Disk.lock(&absent), Err(LockFailure::Failed(FileFailure::Missing(_)))));
    let held = Disk.lock(&fresh)?;
    assert_eq!(Disk.kind(&fresh), Kind::File);
    held.unlock()?;
    assert_eq!(Disk.read_text(&path)?, Text::new("kept".to_owned()));
    Ok(ExitCode::SUCCESS)
}

#[test]
fn disk_stamps_each_file_with_the_time_it_was_written_and_misses_an_absent_one() -> Result<ExitCode, FileFailure> {
    let root = Location::from(env!("CARGO_TARGET_TMPDIR")).join("stamped");
    Folder::emptied(&root)?;
    let written = root.join("stamped.txt");
    Disk.write(&written, Bytes::from("now"))?;
    let stamps = Disk.stamps(&written)?;
    let after = Moment::from(SystemTime::UNIX_EPOCH + Duration::from_hours(490_896));
    assert!([stamps.born, stamps.touched].iter().all(|moment| *moment > after));
    assert_eq!(Met::from(&Disk.stamps(&root.join("absent.txt"))), Met::Missing);
    Ok(ExitCode::SUCCESS)
}

#[test]
fn disk_reads_from_an_offset_or_the_last_bytes_and_misses_an_absent_file() -> Result<ExitCode, FileFailure> {
    let root = Location::from(env!("CARGO_TARGET_TMPDIR")).join("tail");
    Folder::emptied(&root)?;
    let path = root.join("tail.txt");
    Disk.write(&path, Bytes::from("0123456789"))?;
    let after = [0, 9, 10, 16].map(|at| Disk.read_from(&path, Size::new(at)));
    let last = [3, 10, 16].map(|length| Disk.tail(&path, Size::new(length)));
    assert_eq!(
        after.into_iter().collect::<Result<Vec<Bytes>, FileFailure>>()?,
        ["0123456789", "9", "", ""].map(Bytes::from)
    );
    assert_eq!(
        last.into_iter().map(|tail| Ok(tail?.bytes)).collect::<Result<Vec<Bytes>, FileFailure>>()?,
        ["789", "0123456789", "0123456789"].map(Bytes::from)
    );
    assert_eq!(Disk.tail(&path, Size::new(0))?.stamps, Disk.stamps(&path)?);
    assert_eq!(Met::from(&Disk.tail(&root.join("absent.txt"), Size::new(1))), Met::Missing);
    Ok(ExitCode::SUCCESS)
}
