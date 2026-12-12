mod ignored;

use std::ffi::OsString;
use std::io;
use std::process::ExitCode;
use std::time::{Duration, SystemTime};
use test_failure::{Failed, Passed};

use file_ports::{
    Absent, Bytes, Disk, FileFailure, Files, Kind, Location, LockFailure, Naming, Renaming, Size, Stamp, Stamps, Text,
};
use invariants::Ignoring;

use ignored::Ignored;

struct Checks;

impl Checks {
    fn named<Value>(result: &Result<Value, FileFailure>) -> String {
        match result {
            Ok(_) => "ok".to_owned(),
            Err(FileFailure::Missing(_)) => "missing".to_owned(),
            Err(FileFailure::Failed(_)) => "failed".to_owned(),
        }
    }

    fn kept(files: &(impl Files + Sync), root: &Location) -> Result<ExitCode, Failed> {
        let contract = root.join("contract");
        files.create_directories(&contract)?;
        files.create_directories(&root.join("batch"))?;
        let at = |name: &str| contract.join(name);
        let note = files.write(&at("note.txt"), Bytes::from("written"))?;
        assert_eq!(note.size(), files.size(&at("note.txt"))?);
        assert_eq!(files.read(&at("note.txt"))?, Bytes::from("written"));
        assert_eq!(files.read_text(&at("note.txt"))?.read(), "written");
        files.append(&at("log.txt"), &Bytes::from("one "))?;
        files.append(&at("log.txt"), &Bytes::from("two"))?;
        assert_eq!(files.read_text(&at("log.txt"))?, Text::new("one two".to_owned()));
        files.write(&at("from.txt"), Bytes::from("copied"))?;
        files.copy(&at("from.txt"), &at("to.txt"))?;
        assert_eq!(files.read_text(&at("to.txt"))?, Text::new("copied".to_owned()));
        files.create_directories(&at("outer/inner"))?;
        files.write(&at("outer/inner/b.txt"), Bytes::from("b"))?;
        files.write(&at("outer/a.txt"), Bytes::from("a"))?;
        assert_eq!(files.kind(&at("outer/inner")), Kind::Directory);
        let mut entries = files.entries(&at("outer"))?;
        entries.sort();
        assert_eq!(entries, vec![at("outer/a.txt"), at("outer/inner")]);
        let resolved = || {
            let real = files.canonical(&at("outer/a.txt"))?;
            let dotted = files.canonical(&at("outer/./inner/../a.txt"))?;
            assert_eq!(Checks::named(&files.read(&at("outer"))), "failed");
            Ok([real, dotted])
        };
        let [real, dotted] = std::thread::scope(|scope| scope.spawn(resolved).join())
            .ignoring(Ignored::Panicked)
            .unwrap_or_else(|| Err(FileFailure::Failed(io::Error::from(io::ErrorKind::Other))))?;
        assert_eq!(dotted, real);
        let absent = at("absent.txt");
        let missing = [
            Checks::named(&files.read(&absent)),
            Checks::named(&files.read_text(&absent)),
            Checks::named(&files.entries(&absent)),
            Checks::named(&files.canonical(&absent)),
            Checks::named(&files.copy(&absent, &at("copy.txt"))),
            Checks::named(&files.write(&at("absent/inside.txt"), Bytes::from("x"))),
            format!("{:?}", files.kind(&absent)),
        ];
        assert_eq!(missing, ["missing", "missing", "missing", "missing", "missing", "missing", "Missing"]);
        let binary = files.write(&at("binary"), Bytes::new(vec![0xff, 0xfe]));
        assert_eq!(Checks::named(&binary.and_then(|_filed| files.read_text(&at("binary")))), "failed");
        let blocker = files.write(&at("blocker"), Bytes::from(""));
        assert_eq!(Checks::named(&blocker.and_then(|_filed| files.create_directories(&at("blocker/inner")))), "failed");
        files.write(&at("here.txt"), Bytes::from("here"))?;
        assert_eq!(files.kind(&at("here.txt")), Kind::File);
        let held = files.kind(&at("here.txt"));
        assert_eq!((held.only(Kind::File), held.only(Kind::Directory)), (Some(Kind::File), None));
        let outer = files.kind(&at("outer"));
        assert_eq!((outer.only(Kind::Directory), outer.only(Kind::File)), (Some(Kind::Directory), None));
        let here = files.canonical(&at("here.txt"))?;
        Passed::all([
            Passed::equal(&here.name(Naming::Whole), &Some(std::ffi::OsStr::new("here.txt"))),
            Batches::on(files, &root.join("batch")),
        ])
    }
}

#[test]
fn disk_keeps_the_contract_and_answers_path_by_path() -> Result<ExitCode, Failed> {
    let disk = tempfile::tempdir()?;
    Checks::kept(&Disk, &Location::from(disk.path()))
}

#[test]
fn disk_names_a_link() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let target = Location::from(scratch.path()).join("target.txt");
    Disk.write(&target, Bytes::from("t"))?;
    let link = Location::from(scratch.path()).join("link");
    std::os::unix::fs::symlink(&target, &link)?;
    Passed::equal(&Disk.kind(&link), &Kind::Link)
}

test_failure::round_trips! {
    parsed Text => test_failure::Drawn::of("(?s).{0,40}").mapped(Text::new);
}

#[test]
fn a_location_names_its_parts_its_parents_and_what_it_is_under() -> Result<ExitCode, Failed> {
    let path = Location::from("/w/crates/ci/src/mutants.rs");
    let base = Location::from("/w/crates");
    let relative = Location::from("crates/ci");
    let winding = Location::from("/w/crates/../ci");
    let here = Location::from("./crates/../ci");
    let parts: Vec<String> = here.components().map(|part| format!("{part:?}")).collect();
    let ancestors: Vec<String> = base.ancestors().map(|above| above.display().to_string()).collect();
    Passed::all([
        Passed::equal(&path.parent().map(|above| above.display().to_string()), &Some(String::from("/w/crates/ci/src"))),
        Passed::equal(&Location::from("/").parent(), &None),
        Passed::equal(&path.to_str(), &Some("/w/crates/ci/src/mutants.rs")),
        Passed::equal(path.to_string_lossy().as_ref(), "/w/crates/ci/src/mutants.rs"),
        Passed::equal(
            &parts,
            &vec![
                String::from("Current"),
                String::from("Named(\"crates\")"),
                String::from("Up"),
                String::from("Named(\"ci\")"),
            ],
        ),
        Passed::equal(&winding.normalized().display().to_string(), &String::from("/w/ci")),
        Passed::equal(&here.normalized().display().to_string(), &String::from("ci")),
        Passed::equal(
            &winding.components().collect::<Location>().display().to_string(),
            &String::from("/w/crates/../ci"),
        ),
        Passed::equal(&ancestors, &vec![String::from("/w/crates"), String::from("/w"), String::from("/")]),
        Passed::equal(
            &path.strip_prefix(&base).map(|inside| inside.display().to_string()).map_err(|outside| outside.to_string()),
            &Ok(String::from("ci/src/mutants.rs")),
        ),
        Passed::equal(&path.strip_prefix(&relative).is_err(), &true),
        Passed::equal(&path.under(&base).map(|inside| inside.display().to_string()), &Some(path.display().to_string())),
        Passed::equal(&path.under(&relative), &None),
        Passed::equal(&path.absolute().map(|rooted| rooted.display().to_string()), &Some(path.display().to_string())),
        Passed::equal(&relative.absolute(), &None),
    ])
}

#[test]
fn a_location_is_named_and_renamed_by_the_pieces_of_its_last_part() -> Result<ExitCode, Failed> {
    let path = Location::from(String::from("/w/crates/ci/src/mutants.rs"));
    let named = |naming| path.name(naming).map(|part| part.to_string_lossy().into_owned());
    let renamed = |renaming| path.renamed(renaming).display().to_string();
    Passed::all([
        Passed::equal(&named(Naming::Whole), &Some(String::from("mutants.rs"))),
        Passed::equal(&named(Naming::Stem), &Some(String::from("mutants"))),
        Passed::equal(&named(Naming::Extension), &Some(String::from("rs"))),
        Passed::equal(&renamed(Renaming::Extension("json")), &String::from("/w/crates/ci/src/mutants.json")),
        Passed::equal(&renamed(Renaming::AddedExtension("bak")), &String::from("/w/crates/ci/src/mutants.rs.bak")),
        Passed::equal(&renamed(Renaming::Suffix("-old")), &String::from("/w/crates/ci/src/mutants.rs-old")),
        Passed::equal(&Location::new(OsString::from("/w")).display().to_string(), &String::from("/w")),
        Passed::equal(&Location::from(OsString::from("/w")).display().to_string(), &String::from("/w")),
        Passed::equal(&Size::new(4).inner(), &&4),
    ])
}

#[test]
fn a_failure_gives_back_its_error() {
    let missing = io::Error::from(FileFailure::from(io::Error::from(io::ErrorKind::NotFound)));
    let denied = io::Error::from(FileFailure::from(io::Error::from(io::ErrorKind::PermissionDenied)));
    assert_eq!((missing.kind(), denied.kind()), (io::ErrorKind::NotFound, io::ErrorKind::PermissionDenied));
    assert_eq!(
        FileFailure::from(io::Error::from(io::ErrorKind::NotFound)).to_string(),
        io::Error::from(io::ErrorKind::NotFound).to_string()
    );
}

#[test]
fn absent_holds_nothing_and_takes_nothing() {
    let path = &Location::from("a.txt");
    assert!(matches!(Absent.read(path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.read_text(path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.read_from(path, 0), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.tail(path, 0), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.write(path, Bytes::from("a")), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.append(path, &Bytes::from("a")), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.create_directories(path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.copy(path, path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.entries(path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.canonical(path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.size(path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.stamps(path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.touched(path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.retouch(path, SystemTime::UNIX_EPOCH), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.remove(path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.lock(path), Err(LockFailure::Failed(FileFailure::Missing(_)))));
    assert_eq!(Absent.kind(path), Kind::Missing);
}

#[test]
fn inside_names_the_part_below_a_base_and_nothing_for_a_path_outside_it() -> Result<ExitCode, Failed> {
    let base = Location::from("/home/one");
    let below = Location::from("/home/one/two/three.txt");
    Passed::all([
        Passed::equal(&below.inside(&base), &Some(Location::from("two/three.txt"))),
        Passed::equal(&base.inside(&base), &Some(Location::default())),
        Passed::equal(&below.inside(&Location::from("/home/other")), &None),
        Passed::equal(&base.inside(&below), &None),
    ])
}

#[test]
fn a_path_names_its_parts_its_parent_and_its_ancestors_and_reads_back_as_the_text_it_was_made_of()
-> Result<ExitCode, Failed> {
    let path = Location::from("/home/one/two.txt".to_owned());
    let parts: Vec<std::ffi::OsString> = path.components().map(|part| part.as_os_str().to_owned()).collect();
    let ancestors: Vec<Location> = path.ancestors().collect();
    let renamed = [
        path.renamed(Renaming::Extension("md")),
        path.renamed(Renaming::AddedExtension("bak")),
        path.renamed(Renaming::Suffix(".old")),
    ];
    Passed::all([
        Passed::equal(&path.parent(), &Some(Location::from("/home/one"))),
        Passed::equal(&Location::from("one.txt").parent(), &Some(Location::default())),
        Passed::equal(&path.to_str(), &Some("/home/one/two.txt")),
        Passed::equal(&path.to_string_lossy().into_owned(), &"/home/one/two.txt".to_owned()),
        Passed::equal(&path.absolute(), &Some(&path)),
        Passed::equal(&Location::from("one/two.txt").absolute(), &None),
        Passed::equal(&Location::from("/home/./one/../one/two.txt").normalized(), &path),
        Passed::equal(&parts.len(), &4),
        Passed::equal(&parts.into_iter().collect::<Location>(), &path),
        Passed::equal(
            &ancestors,
            &vec![path.clone(), Location::from("/home/one"), Location::from("/home"), Location::from("/")],
        ),
        Passed::equal(
            &renamed,
            &[
                Location::from("/home/one/two.md"),
                Location::from("/home/one/two.txt.bak"),
                Location::from("/home/one/two.txt.old".to_owned()),
            ],
        ),
    ])
}

#[test]
fn disk_removes_a_file_a_link_or_a_whole_tree_and_misses_an_absent_one() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let at = |name: &str| Location::from(scratch.path()).join(name);
    Disk.create_directories(&at("tree/inner"))?;
    Disk.write(&at("tree/inner/leaf.txt"), Bytes::from("leaf"))?;
    Disk.write(&at("file.txt"), Bytes::from("file"))?;
    std::os::unix::fs::symlink(at("tree"), at("link"))?;
    let removed = ["link", "tree", "file.txt", "absent.txt"].map(|name| Checks::named(&Disk.remove(&at(name))));
    let left = ["link", "tree", "file.txt"].map(|name| Disk.kind(&at(name)));
    Passed::equal(
        &(removed, left, Disk.entries(&Location::from(scratch.path()))?),
        &(["ok", "ok", "ok", "missing"].map(str::to_owned), [Kind::Missing; 3], Vec::new()),
    )
}

#[test]
fn disk_dates_the_last_touch_of_a_file_and_misses_an_absent_one() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let written = Location::from(scratch.path()).join("touched.txt");
    Disk.write(&written, Bytes::from("now"))?;
    let touched = Disk.touched(&written)?;
    let stamped = Disk.stamps(&written)?.dated(Stamp::Touched);
    let absent = Checks::named(&Disk.touched(&Location::from(scratch.path()).join("absent.txt")));
    Passed::equal(&(touched > Written::after(), touched, absent.as_str()), &(true, stamped, "missing"))
}

#[test]
fn disk_retouches_a_file_to_the_time_given_and_keeps_its_size() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let written = Location::from(scratch.path()).join("aged.txt");
    Disk.write(&written, Bytes::from("aged"))?;
    let then = SystemTime::UNIX_EPOCH + Duration::from_hours(24);
    let retouched = Disk.retouch(&written, then)?;
    let absent = Checks::named(&Disk.retouch(&Location::from(scratch.path()).join("absent.txt"), then));
    Passed::equal(&(retouched.size(), Disk.touched(&written)?, absent.as_str()), &(Size::new(4), then, "missing"))
}

#[test]
fn disk_lets_one_holder_lock_a_file_at_a_time_and_keeps_its_bytes() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let path = Location::from(scratch.path()).join("held.lock");
    Disk.write(&path, Bytes::from("kept"))?;
    let first = Disk.lock(&path)?;
    let second = matches!(Disk.lock(&path), Err(LockFailure::Taken));
    let unlocked = first.unlock()?;
    let third = Disk.lock(&path)?;
    let unopened = Disk.lock(&Location::from(scratch.path()).join("absent/held.lock"));
    let fresh = Disk
        .lock(&Location::from(scratch.path()).join("fresh.lock"))
        .map(|_locked| Disk.kind(&Location::from(scratch.path()).join("fresh.lock")));
    Passed::all([
        Passed::equal(&(second, unlocked == third.unlock()?), &(true, true)),
        Passed::equal(&Disk.read_text(&path)?, &Text::new("kept".to_owned())),
        Passed::equal(&matches!(unopened, Err(LockFailure::Failed(FileFailure::Missing(_)))), &true),
        Passed::equal(&fresh?, &Kind::File),
    ])
}

struct Batches;

impl Batches {
    fn on(files: &impl Files, root: &Location) -> Result<ExitCode, Failed> {
        files.write(&root.join("deep.txt"), Bytes::from("12345"))?;
        let deep = files.size(&root.join("deep.txt"))?;
        assert_eq!((deep, *deep.inner()), (Size::new(5), 5));
        assert_eq!(Size::from(&Bytes::from("123")), Size::new(3));
        Passed::equal(&matches!(files.size(&root.join("nothing-here")), Err(FileFailure::Missing(_))), &true)
    }
}

struct Written;

impl Written {
    const AFTER: Duration = Duration::from_hours(490_896);

    fn after() -> SystemTime {
        SystemTime::UNIX_EPOCH + Written::AFTER
    }
}

#[test]
fn disk_stamps_each_file_with_the_time_it_was_written_and_misses_an_absent_one() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let written = Location::from(scratch.path()).join("stamped.txt");
    Disk.write(&written, Bytes::from("now"))?;
    let stamped = [Disk.stamps(&written), Disk.stamps(&Location::from(scratch.path()).join("absent.txt"))];
    let dated = |stamps: &Stamps| [Stamp::Born, Stamp::Touched].map(|stamp| stamps.dated(stamp) > Written::after());
    Passed::equal(
        &matches!(stamped.as_slice(), [Ok(stamps), Err(FileFailure::Missing(_))] if dated(stamps) == [true, true]),
        &true,
    )
}

struct Tails;

impl Tails {
    fn of(files: &impl Files, root: &Location, offset: u64) -> Option<Bytes> {
        let path = root.join("tail.txt");
        files
            .write(&path, Bytes::from("0123456789"))
            .and_then(|_filed| files.read_from(&path, offset))
            .ignoring(Ignored::Failing)
    }
}

#[test]
fn read_from_returns_the_bytes_after_the_offset() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let tails: Vec<Option<Bytes>> = (0..16).map(|at| Tails::of(&Disk, &Location::from(scratch.path()), at)).collect();
    let wanted: Vec<Option<Bytes>> =
        (0..16_usize).map(|at| Some(Bytes::from("0123456789".get(at..).unwrap_or_default()))).collect();
    Passed::equal(&tails, &wanted)
}

#[test]
fn tail_returns_the_last_bytes_with_the_stamps_and_misses_an_absent_file() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let path = Location::from(scratch.path()).join("tail.txt");
    Disk.write(&path, Bytes::from("0123456789"))?;
    let tails =
        [3, 10, 16].map(|length| Disk.tail(&path, length).map(|trailing| trailing.bytes).ignoring(Ignored::Failing));
    let stamps = Disk.tail(&path, 0)?.stamps;
    let absent = Checks::named(&Disk.tail(&Location::from(scratch.path()).join("absent.txt"), 1));
    Passed::all([
        Passed::equal(
            &tails,
            &[Some(Bytes::from("789")), Some(Bytes::from("0123456789")), Some(Bytes::from("0123456789"))],
        ),
        Passed::equal(&(stamps, absent.as_str()), &(Disk.stamps(&path)?, "missing")),
    ])
}
