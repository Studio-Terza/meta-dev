mod ignored;

use std::io;
use std::process::ExitCode;
use std::time::{Duration, SystemTime};
use test_failure::{Failed, Passed};

use file_ports::{
    Absent, Bytes, Disk, FileFailure, Files, Kind, Location, LockFailure, Memory, Naming, Size, Stamp, Stamps, Text,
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
    assert!(matches!(Absent.remove(path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.lock(path), Err(LockFailure::Failed(FileFailure::Missing(_)))));
    assert_eq!(Absent.kind(path), Kind::Missing);
}

#[test]
fn disk_removes_a_file_a_link_or_a_whole_tree_and_misses_an_absent_one() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let at = |name: &str| Location::from(scratch.path()).join(name);
    Disk.create_directories(&at("tree"))?;
    std::os::unix::fs::symlink(at("tree"), at("link"))?;
    let link = [Checks::named(&Disk.remove(&at("link"))), format!("{:?}", Disk.kind(&at("link")))];
    let memory = Memory::default();
    memory.create_directories(&Location::from("/memory"))?;
    Passed::all([
        Passed::equal(&link, &["ok".to_owned(), "Missing".to_owned()]),
        Removals::of(&Disk, &Location::from(scratch.path())),
        Removals::of(&memory, &Location::from("/memory")),
    ])
}

#[test]
fn memory_keeps_the_contract_and_answers_path_by_path() -> Result<ExitCode, Failed> {
    let memory = Memory::default();
    let root = Location::from("/memory");
    memory.create_directories(&root)?;
    Checks::kept(&memory, &root)
}

struct Removals;

impl Removals {
    fn of(files: &impl Files, root: &Location) -> Result<ExitCode, Failed> {
        let at = |name: &str| root.join(name);
        files.create_directories(&at("tree/inner"))?;
        files.write(&at("tree/inner/leaf.txt"), Bytes::from("leaf"))?;
        files.write(&at("file.txt"), Bytes::from("file"))?;
        let removed = ["tree", "file.txt", "absent.txt"].map(|name| Checks::named(&files.remove(&at(name))));
        let left = ["tree", "tree/inner/leaf.txt", "file.txt"].map(|name| files.kind(&at(name)));
        Passed::equal(
            &(removed, left, files.entries(root)?),
            &(["ok", "ok", "missing"].map(str::to_owned), [Kind::Missing; 3], Vec::new()),
        )
    }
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
        assert_eq!(files.size(&root.join("deep.txt"))?, Size::new(5));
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

    fn all(files: &impl Files, root: &Location) -> Vec<Option<Bytes>> {
        (0..16).map(|at| Tails::of(files, root, at)).collect()
    }

    fn last(files: &impl Files, root: &Location) -> Result<[Option<Bytes>; 3], FileFailure> {
        let path = root.join("tail.txt");
        files.write(&path, Bytes::from("0123456789"))?;
        Ok([3, 10, 16]
            .map(|length| files.tail(&path, length).map(|trailing| trailing.bytes).ignoring(Ignored::Failing)))
    }
}

#[test]
fn read_from_returns_the_bytes_after_the_offset() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let memory = Memory::default();
    memory.create_directories(&Location::from("/memory"))?;
    let wanted: Vec<Option<Bytes>> =
        (0..16_usize).map(|at| Some(Bytes::from("0123456789".get(at..).unwrap_or_default()))).collect();
    Passed::equal(
        &[Tails::all(&Disk, &Location::from(scratch.path())), Tails::all(&memory, &Location::from("/memory"))],
        &[wanted.clone(), wanted],
    )
}

#[test]
fn tail_returns_the_last_bytes_with_the_stamps_and_misses_an_absent_file() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let path = Location::from(scratch.path()).join("tail.txt");
    let memory = Memory::default();
    memory.create_directories(&Location::from("/memory"))?;
    let tails =
        [Tails::last(&Disk, &Location::from(scratch.path()))?, Tails::last(&memory, &Location::from("/memory"))?];
    let stamps = Disk.tail(&path, 0)?.stamps;
    let absent = Checks::named(&Disk.tail(&Location::from(scratch.path()).join("absent.txt"), 1));
    let wanted = [Some(Bytes::from("789")), Some(Bytes::from("0123456789")), Some(Bytes::from("0123456789"))];
    Passed::all([
        Passed::equal(&tails, &[wanted.clone(), wanted]),
        Passed::equal(&(stamps, absent.as_str()), &(Disk.stamps(&path)?, "missing")),
    ])
}
