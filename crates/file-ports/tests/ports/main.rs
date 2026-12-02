mod ignored;

use std::io;
use std::path::Path;
use std::process::ExitCode;
use test_failure::{Failed, Passed};

use file_ports::{Absent, Bytes, Disk, FileFailure, Files, Kind, Memory, Offset, Size, Stamp, Stamps, Text};
use invariants::Ignoring;
use newtype::Wrapping;
use timer_ports::Wall;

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

    fn kept(files: &(impl Files + Sync), root: &Path) -> Result<ExitCode, Failed> {
        let contract = root.join("contract");
        files.create_directories(&contract)?;
        files.create_directories(&root.join("batch"))?;
        let at = |name: &str| contract.join(name);
        let note = files.write(&at("note.txt"), Bytes::from("written"))?;
        assert_eq!(note.size(), files.size(&at("note.txt"))?);
        assert_eq!(files.read(&at("note.txt"))?, Bytes::from("written"));
        assert_eq!(files.read_text(&at("note.txt"))?.as_ref(), "written");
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
            Passed::equal(&here.file_name(), &Some(std::ffi::OsStr::new("here.txt"))),
            Batches::on(files, &root.join("batch")),
        ])
    }
}

#[test]
fn disk_and_memory_keep_the_contract_and_answer_path_by_path() -> Result<ExitCode, Failed> {
    let disk = tempfile::tempdir()?;
    Passed::all([
        Checks::kept(&Disk, disk.path()),
        Checks::kept(&Memory::default(), Path::new("/scratch")),
        Checks::kept(&Memory::default(), Path::new("scratch")),
    ])
}

#[test]
fn memory_touches_a_held_path_and_misses_an_absent_one() -> Result<ExitCode, Failed> {
    let memory = Memory::default();
    let written = memory.write(Path::new("stamped.txt"), Bytes::from("now")).map(|_filed| Wall::now())?;
    let born = memory.stamps(Path::new("stamped.txt"))?.dated(Stamp::Born);
    let touched = memory.touch(Path::new("stamped.txt"), Wall::new(WRITTEN_AFTER))?;
    let absent = memory.touch(Path::new("absent.txt"), Wall::new(WRITTEN_AFTER));
    Passed::all([
        Passed::when(born.into_inner() <= written.into_inner()),
        Passed::equal(&touched, &memory.stamps(Path::new("stamped.txt"))?),
        Passed::equal(&touched.dated(Stamp::Touched), &Wall::new(WRITTEN_AFTER)),
        Passed::equal(&touched.dated(Stamp::Born), &born),
        Passed::when(matches!(absent, Err(FileFailure::Missing(_)))),
        Passed::when(matches!(memory.stamps(Path::new("absent.txt")), Err(FileFailure::Missing(_)))),
    ])
}

#[test]
fn disk_names_a_link() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let target = scratch.path().join("target.txt");
    Disk.write(&target, Bytes::from("t"))?;
    let link = scratch.path().join("link");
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
    let path = Path::new("/a.txt");
    assert!(matches!(Absent.read(path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.read_text(path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.read_from(path, Offset::default()), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.write(path, Bytes::from("a")), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.append(path, &Bytes::from("a")), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.create_directories(path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.copy(path, path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.entries(path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.canonical(path), Err(FileFailure::Missing(_))));
    assert!(matches!(Absent.size(path), Err(FileFailure::Missing(_))));
    assert_eq!(Absent.kind(path), Kind::Missing);
}

struct Batches;

impl Batches {
    fn on(files: &impl Files, root: &Path) -> Result<ExitCode, Failed> {
        files.write(&root.join("deep.txt"), Bytes::from("12345"))?;
        assert_eq!(files.size(&root.join("deep.txt"))?, Size::new(5));
        Passed::when(matches!(files.size(&root.join("nothing-here")), Err(FileFailure::Missing(_))))
    }
}

const WRITTEN_AFTER: i64 = 1_767_225_600_000_000_000;

#[test]
fn disk_stamps_each_file_with_the_time_it_was_written_and_misses_an_absent_one() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let written = scratch.path().join("stamped.txt");
    Disk.write(&written, Bytes::from("now"))?;
    let stamped = [Disk.stamps(&written), Disk.stamps(&scratch.path().join("absent.txt"))];
    let dated =
        |stamps: &Stamps| [Stamp::Born, Stamp::Touched].map(|stamp| stamps.dated(stamp).into_inner() > WRITTEN_AFTER);
    Passed::when(
        matches!(stamped.as_slice(), [Ok(stamps), Err(FileFailure::Missing(_))] if dated(stamps) == [true, true]),
    )
}

struct Tails;

impl Tails {
    fn of(files: &impl Files, root: &Path, offset: Offset) -> Option<Bytes> {
        let path = root.join("tail.txt");
        files
            .write(&path, Bytes::from("0123456789"))
            .and_then(|_filed| files.read_from(&path, offset))
            .ignoring(Ignored::Failing)
    }
}

#[test]
fn read_from_returns_the_bytes_after_the_offset_alike_on_disk_and_in_memory() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let memory = Memory::default();
    let offsets = (0..16).map(Offset::try_new).collect::<Result<Vec<Offset>, _>>()?;
    let read = |at| [Tails::of(&Disk, scratch.path(), at), Tails::of(&memory, Path::new(""), at)];
    let tails: Vec<[Option<Bytes>; 2]> = offsets.into_iter().map(read).collect();
    let wanted: Vec<[Option<Bytes>; 2]> = (0..16_usize)
        .map(|at| [(); 2].map(|()| Some(Bytes::from("0123456789".get(at..).unwrap_or_default()))))
        .collect();
    Passed::equal(&tails, &wanted)
}
