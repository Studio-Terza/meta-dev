#![deny(clippy::wildcard_enum_match_arm)]

mod lint;

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, SystemTime};
use test_failure::{Cases, Failed, Golden, Passed};

use console_ports::{Complaint, Heard, Shown, Variables};
use design::{Cli, Failure};
use machine::{Answered, Asked};
use newtype::Wrapping;
use serde::Deserialize;
use tempfile::TempDir;
use timer_ports::Wall;
use transcript_ports::ProjectSlug;

use ports::Design;

const STORIES: &str = "tests/behaviour/stories.toml";
const GOLDEN: &str = "tests/behaviour/stories.txt";
const WORKSPACE: &str = "work";
const HARNESS: &str = "tmp";
const AGENT: &str = "work/agent";
const PLACED: &str = "placed";
const LOCAL: &str = "queue = \"placed/queue.toml\"\nspecs = \"placed/specs\"\ncheckout = \"work/main\"\n";

#[derive(Debug, Deserialize)]
struct Stories {
    story: Vec<Story>,
}

#[derive(Debug, Deserialize)]
struct Story {
    name: String,
    local: Option<String>,
    queue: Option<String>,
    settings: Option<String>,
    spec: Option<String>,
    #[serde(default)]
    records: Vec<String>,
    #[serde(default)]
    shells: Vec<Task>,
    #[serde(default)]
    agents: Vec<Task>,
    #[serde(default)]
    repositories: Vec<PathBuf>,
    step: Vec<Step>,
}

#[derive(Debug, Deserialize)]
struct Task {
    file: String,
    text: String,
    #[serde(default)]
    quiet: u64,
}

#[derive(Debug, Deserialize)]
struct Step {
    words: Vec<String>,
    #[serde(default)]
    input: String,
    #[serde(default)]
    heard: Vec<Answered>,
    #[serde(default)]
    append: Vec<String>,
}

#[derive(Debug)]
struct Home {
    directory: TempDir,
    at: Wall,
    settings: PathBuf,
    transcript: PathBuf,
    shells: PathBuf,
}

impl Home {
    fn new() -> Result<Home, Failed> {
        let directory = TempDir::new()?;
        let root = directory.path().to_path_buf();
        let slug = ProjectSlug::of(&root.join(WORKSPACE).to_string_lossy());
        fs::create_dir_all(root.join(WORKSPACE).join(".meta"))?;
        fs::create_dir_all(root.join(PLACED))?;
        Ok(Home {
            directory,
            at: Wall::now(),
            settings: root.join(WORKSPACE).join(".claude/settings.local.json"),
            transcript: root.join(".claude/projects").join(&slug).join("s.jsonl"),
            shells: root.join(HARNESS).join(&slug).join("s/tasks"),
        })
    }

    fn root(&self) -> &Path {
        self.directory.path()
    }

    fn appended(&self, records: &[String]) -> Result<PathBuf, Failed> {
        fs::create_dir_all(self.transcript.with_file_name(""))?;
        let lines: String = records.iter().flat_map(|record| [record.as_str(), "\n"]).collect();
        File::options().create(true).append(true).open(&self.transcript)?.write_all(lines.as_bytes())?;
        Ok(self.transcript.clone())
    }

    fn set(&self, story: &Story) -> Result<Vec<PathBuf>, Failed> {
        let placed = self.root().join(PLACED);
        let local = self.root().join(WORKSPACE).join(".meta/local.toml");
        fs::write(local, story.local.as_deref().unwrap_or(LOCAL))?;
        story.queue.as_ref().map_or(Ok(()), |queue| fs::write(placed.join("queue.toml"), queue))?;
        story.settings.as_ref().map_or(Ok(()), |settings| {
            fs::create_dir_all(self.settings.with_file_name(""))?;
            fs::write(&self.settings, settings)
        })?;
        story.spec.as_ref().map_or(Ok(()), |spec| {
            fs::create_dir_all(placed.join("specs"))?;
            fs::write(placed.join("specs/tools-retirement.md"), spec)
        })?;
        self.appended(&story.records)?;
        story
            .repositories
            .iter()
            .try_for_each(|repository| fs::create_dir_all(self.root().join(repository).join(".git")))?;
        let agents = self.transcript.with_extension("").join("subagents");
        let tasks = story.agents.iter().map(|agent| (&agents, agent));
        tasks
            .chain(story.shells.iter().map(|shell| (&self.shells, shell)))
            .map(|(folder, task)| self.task(folder, task))
            .collect()
    }

    fn task(&self, folder: &Path, task: &Task) -> Result<PathBuf, Failed> {
        fs::create_dir_all(folder)?;
        let written = folder.join(&task.file);
        fs::write(&written, &task.text)?;
        File::options()
            .write(true)
            .open(&written)?
            .set_modified(SystemTime::from(self.at) - Duration::from_mins(task.quiet))?;
        Ok(written)
    }

    fn heard(&self, step: &Step) -> String {
        let root = OsString::from(self.root());
        let named = [
            ("HOME", root.clone()),
            ("PWD", root),
            ("SLUG", self.transcript.parent().and_then(Path::file_name).map_or_default(OsString::from)),
            ("HARNESS", OsString::from(HARNESS)),
        ];
        let environment: Variables = named
            .map(|(name, value)| (OsString::from(name), value))
            .into_iter()
            .collect::<Variables>()
            .hearing(Heard::new(step.input.clone()));
        let rooted = ["--workspace", WORKSPACE, "--harness", HARNESS].map(str::to_owned);
        let spoken = rooted.into_iter().chain(step.words.iter().cloned()).map(OsString::from);
        let start = self.at;
        let uttered = Cli::new(&environment).recorded(spoken, start, &step.heard);
        let shown = AsRef::<Shown>::as_ref(&uttered).clone();
        let calls: String = AsRef::<[Asked]>::as_ref(&uttered).iter().map(|asked| self.call(start, asked)).collect();
        let ended = uttered.ended().map_err(|failure: Failure| failure.to_string());
        let answer = console_ports::Answer::reported(ended.as_ref()).showing(&shown);
        let complaint: &Complaint = answer.as_ref();
        format!("{shown}{ended:?} {:?} {:?}\n{calls}", answer.code(), AsRef::<str>::as_ref(complaint))
    }

    fn call(&self, start: Wall, asked: &Asked) -> String {
        match asked {
            Asked::Paused(pause) => format!("pause {}\n", pause.into_inner()),
            Asked::Said(line) => format!("say {line}\n"),
            Asked::Read(path) => format!("read {}\n", path.display()),
            Asked::Wrote(path, text) | Asked::Appended(path, text) => format!("file {}:\n{text}\n", path.display()),
            Asked::Ran(calls) => calls
                .iter()
                .map(|call| {
                    let rooted = |word: &String| match Path::new(word).strip_prefix(self.root()) {
                        Ok(inside) => inside.display().to_string(),
                        Err(_outside) => word.clone(),
                    };
                    let spoken = [call.program().to_owned()].into_iter().chain(call.arguments().iter().map(rooted));
                    let shown = match call.directory().strip_prefix(self.root()) {
                        Ok(relative) => relative,
                        Err(_outside) => call.directory(),
                    };
                    let elsewhere = Some(shown).filter(|directory| *directory != Path::new(AGENT));
                    let place = elsewhere.map_or_else(String::new, |directory| format!(" in {}", directory.display()));
                    let fed = call.input().map_or_else(String::new, |prompt| format!(" fed:\n{prompt}\n"));
                    let after = Duration::from(call.deadline().into_inner().since(start)).as_secs();
                    format!("+{after} {}{place}{fed}\n", spoken.collect::<Vec<_>>().join(" "))
                })
                .collect::<Vec<String>>()
                .concat(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
enum Untold {
    #[error("story {story:?} failed: {failed}")]
    Failed { story: String, failed: String },
    #[error("a story's thread panicked")]
    Panicked,
}

impl Story {
    fn joined(running: Vec<thread::ScopedJoinHandle<'_, Result<String, Untold>>>) -> Vec<Result<String, Untold>> {
        running
            .into_iter()
            .map(|handle| match handle.join() {
                Ok(told) => told,
                Err(_panicked) => Err(Untold::Panicked),
            })
            .collect()
    }

    fn all() -> Result<Vec<Story>, Failed> {
        Ok(Cases::read::<Stories>(&Path::new(env!("CARGO_MANIFEST_DIR")).join(STORIES))?.story)
    }

    fn shown(&self) -> Result<String, Failed> {
        let home = Home::new()?;
        home.set(self)?;
        let steps: Vec<String> = self
            .step
            .iter()
            .map(|step| {
                home.appended(&step.append)?;
                let said = home.heard(step);
                Ok(format!("$ {} < {}\n{said}", step.words.join(" "), step.input))
            })
            .collect::<Result<_, Failed>>()?;
        let queue = match fs::read_to_string(home.root().join(PLACED).join("queue.toml")) {
            Ok(queued) => format!("queue:\n{queued}"),
            Err(_absent) => String::new(),
        };
        let settings = match fs::read_to_string(&home.settings) {
            Ok(written) => format!("settings:\n{written}"),
            Err(_absent) => String::new(),
        };
        Ok(format!("## {}\n{}{queue}{settings}\n", self.name, steps.concat()))
    }
}

#[test]
fn every_story_says_what_its_golden_says() -> Result<ExitCode, Failed> {
    let stories = Story::all()?;
    let told: Vec<Result<String, Untold>> = thread::scope(|scope| {
        let running: Vec<thread::ScopedJoinHandle<'_, Result<String, Untold>>> = stories
            .iter()
            .map(|story| {
                scope.spawn(move || {
                    story
                        .shown()
                        .map_err(|failed| Untold::Failed { story: story.name.clone(), failed: format!("{failed:?}") })
                })
            })
            .collect();
        Story::joined(running)
    });
    let shown: String = told.into_iter().collect::<Result<_, Untold>>()?;
    Golden::at(Path::new(env!("CARGO_MANIFEST_DIR")), GOLDEN).checked(&shown)
}

mod ports {
    use std::io::Write;
    use std::path::Path;
    use std::process::{Command, Output, Stdio};
    use test_failure::Failed;

    #[derive(Debug)]
    pub struct Design;

    impl Design {
        pub fn fed(home: &Path, at: &Path, arguments: &[&str], input: &str) -> Result<Output, Failed> {
            let mut child = Command::new(env!("CARGO_BIN_EXE_design"))
                .env("HOME", home)
                .env("PWD", at)
                .current_dir(at)
                .args(arguments)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()?;
            child.stdin.take().ok_or("the child's stdin is not piped")?.write_all(input.as_bytes())?;
            Ok(child.wait_with_output()?)
        }
    }
}

#[test]
fn the_design_binary_wires_the_real_ports_reads_its_event_from_standard_input_and_lints() -> Result<ExitCode, Failed> {
    let home = TempDir::new()?;
    let slug = ProjectSlug::of(&home.path().join(WORKSPACE).to_string_lossy());
    fs::create_dir_all(home.path().join(".claude/projects").join(slug))?;
    fs::create_dir_all(home.path().join(WORKSPACE))?;
    let edit = r#"{"cwd":"work","hook_event_name":"PreToolUse","session_id":"s","tool_input":{"command":"sed -i x y"},"tool_name":"Bash"}"#;
    let ran = ["--workspace", WORKSPACE, "hook", "pre-tool-use"];
    let [fed_edit, fed_garbage] = [edit, "not json"].map(|input| Design::fed(home.path(), home.path(), &ran, input));
    let [denied, unreadable] = [fed_edit?, fed_garbage?];
    assert_eq!(
        (denied.status.code(), denied.stdout.is_empty(), unreadable.status.code(), unreadable.stdout.is_empty()),
        (Some(0_i32), false, Some(1_i32), true)
    );
    Design::fed(home.path(), home.path(), &["--workspace", WORKSPACE, "hook", "--install"], "")?;
    let settings = fs::read_to_string(home.path().join(WORKSPACE).join(".claude/settings.local.json"))?;
    let user = fs::metadata(home.path())?.uid();
    let linted = ["nowhere", "tests/.lint/clean"]
        .map(|root| Design::fed(home.path(), Path::new(env!("CARGO_MANIFEST_DIR")), &["lint", root], ""));
    let codes = linted.into_iter().map(|run| Ok(run?.status.code())).collect::<Result<Vec<Option<i32>>, Failed>>()?;
    Passed::all([
        Passed::when(settings.contains(&format!("--harness \\\"/private/tmp/claude-{user}\\\""))),
        Passed::equal(&codes, &vec![Some(1_i32), Some(0_i32)]),
    ])
}
