#![deny(clippy::wildcard_enum_match_arm)]

mod lint;

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, SystemTime};
use test_failure::{Failed, Passed};

use console_ports::{Argument, Complaint, Heard, Shown, Variable, Variables};
use design::{Cli, Failure};
use file_ports::Location;
use machine::{Answered, Asked};
use newtype::Wrapping;
use serde::Deserialize as Deserialized;
use tempfile::TempDir;
use timer_ports::Wall;
use transcript_ports::ProjectSlug;

use ports::Design;
use words::{Quiet, Spot, Text};

const STORIES: &str = "tests/behaviour/stories.toml";
const GOLDEN: &str = "tests/behaviour/stories.txt";
const WORKSPACE: &str = "work";
const HARNESS: &str = "tmp";
const AGENT: &str = "work/agent";
const PLACED: &str = "placed";
const LOCAL: &str = "queue = \"placed/queue.toml\"\nspecs = \"placed/specs\"\ncheckout = \"work/main\"\n";

mod words {
    use std::path::PathBuf;

    use newtype::{Deserialize, Display, Newtype};

    #[derive(Newtype, Deserialize, Display, Clone, Debug, Default, PartialEq, Eq)]
    pub struct Text(pub String);

    #[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
    pub struct Spot(pub PathBuf);

    #[derive(Newtype, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Quiet(pub u64);
}

#[derive(Debug, Deserialized)]
struct Stories {
    story: Vec<Story>,
}

#[derive(Debug, Deserialized)]
struct Story {
    name: Text,
    local: Option<Text>,
    queue: Option<Text>,
    settings: Option<Text>,
    spec: Option<Text>,
    #[serde(default)]
    records: Vec<Text>,
    #[serde(default)]
    shells: Vec<Task>,
    #[serde(default)]
    agents: Vec<Task>,
    #[serde(default)]
    repositories: Vec<Spot>,
    step: Vec<Step>,
}

#[derive(Debug, Deserialized)]
struct Task {
    file: Text,
    text: Text,
    #[serde(default)]
    quiet: Quiet,
}

#[derive(Debug, Deserialized)]
struct Step {
    words: Vec<Text>,
    #[serde(default)]
    input: Text,
    #[serde(default)]
    heard: Vec<Answered>,
    #[serde(default)]
    append: Vec<Text>,
}

#[derive(Debug)]
struct Home {
    directory: TempDir,
    at: Wall,
    settings: Spot,
    transcript: Spot,
    shells: Spot,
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
            settings: Spot(root.join(WORKSPACE).join(".claude/settings.local.json")),
            transcript: Spot(root.join(".claude/projects").join(AsRef::<OsStr>::as_ref(&slug)).join("s.jsonl")),
            shells: Spot(root.join(HARNESS).join(AsRef::<OsStr>::as_ref(&slug)).join("s/tasks")),
        })
    }

    fn root(&self) -> Spot {
        Spot(self.directory.path().to_path_buf())
    }

    fn appended(&self, records: &[Text]) -> Result<Spot, Failed> {
        fs::create_dir_all(self.transcript.0.with_file_name(""))?;
        let lines: String = records.iter().flat_map(|record| [record.0.as_str(), "\n"]).collect();
        File::options().create(true).append(true).open(&self.transcript.0)?.write_all(lines.as_bytes())?;
        Ok(self.transcript.clone())
    }

    fn set(&self, story: &Story) -> Result<Vec<Spot>, Failed> {
        let root = self.root().0;
        let placed = root.join(PLACED);
        let local = root.join(WORKSPACE).join(".meta/local.toml");
        fs::write(local, story.local.as_ref().map_or(LOCAL, |written| written.0.as_str()))?;
        story.queue.as_ref().map_or(Ok(()), |queue| fs::write(placed.join("queue.toml"), &queue.0))?;
        story.settings.as_ref().map_or(Ok(()), |settings| {
            fs::create_dir_all(self.settings.0.with_file_name(""))?;
            fs::write(&self.settings.0, &settings.0)
        })?;
        story.spec.as_ref().map_or(Ok(()), |spec| {
            fs::create_dir_all(placed.join("specs"))?;
            fs::write(placed.join("specs/tools-retirement.md"), &spec.0)
        })?;
        self.appended(&story.records)?;
        story
            .repositories
            .iter()
            .try_for_each(|repository| fs::create_dir_all(root.join(&repository.0).join(".git")))?;
        let agents = Spot(self.transcript.0.with_extension("").join("subagents"));
        let tasks = story.agents.iter().map(|agent| (&agents, agent));
        tasks
            .chain(story.shells.iter().map(|shell| (&self.shells, shell)))
            .map(|(folder, task)| self.task(folder, task))
            .collect()
    }

    fn task(&self, folder: &Spot, task: &Task) -> Result<Spot, Failed> {
        fs::create_dir_all(&folder.0)?;
        let written = folder.0.join(&task.file.0);
        fs::write(&written, &task.text.0)?;
        File::options()
            .write(true)
            .open(&written)?
            .set_modified(SystemTime::from(self.at) - Duration::from_mins(task.quiet.0))?;
        Ok(Spot(written))
    }

    fn heard(&self, step: &Step) -> Text {
        let root = OsString::from(&self.root().0);
        let named = [
            ("HOME", root.clone()),
            ("PWD", root),
            ("SLUG", self.transcript.0.parent().and_then(Path::file_name).map_or_default(OsString::from)),
            ("HARNESS", OsString::from(HARNESS)),
        ];
        let environment: Variables = named
            .map(|(name, value)| Variable::new(OsString::from(name), value))
            .into_iter()
            .collect::<Variables>()
            .hearing(Heard::new(step.input.0.clone()));
        let rooted = ["--workspace", WORKSPACE, "--harness", HARNESS].map(str::to_owned);
        let spoken = rooted
            .into_iter()
            .chain(step.words.iter().map(|word| word.0.clone()))
            .map(|word| Argument::new(OsString::from(word)));
        let start = self.at;
        let uttered = Cli::new(&environment).recorded(spoken, start, &step.heard);
        let shown = AsRef::<Shown>::as_ref(&uttered).clone();
        let calls: String = AsRef::<[Asked]>::as_ref(&uttered).iter().map(|asked| self.call(start, asked).0).collect();
        let ended = uttered.ended().map_err(|failure: Failure| failure.to_string());
        let answer = console_ports::Answer::reported(ended.as_ref()).showing(shown.read());
        let complaint: &Complaint = answer.as_ref();
        Text(format!("{}{ended:?} {:?} {:?}\n{calls}", shown.read(), answer.code(), complaint.read()))
    }

    fn call(&self, start: Wall, asked: &Asked) -> Text {
        let root = self.root().0;
        Text(match asked {
            Asked::Paused(pause) => format!("pause {}\n", pause.into_inner()),
            Asked::Said(line) => format!("say {line}\n"),
            Asked::Read(path) => format!("read {}\n", path.inner().display()),
            Asked::Wrote(path, text) | Asked::Appended(path, text) => {
                format!("file {}:\n{text}\n", path.inner().display())
            }
            Asked::Ran(calls) => calls
                .iter()
                .map(|call| {
                    let rooted = |word: &String| match Path::new(word).strip_prefix(&root) {
                        Ok(inside) => inside.display().to_string(),
                        Err(_outside) => word.clone(),
                    };
                    let spoken = [call.program().to_owned()].into_iter().chain(call.arguments().iter().map(rooted));
                    let inside = call.directory().strip_prefix(&Location::from(root.as_path()));
                    let shown = match &inside {
                        Ok(relative) => relative,
                        Err(_outside) => call.directory(),
                    };
                    let elsewhere = Some(shown).filter(|directory| **directory != Location::from(AGENT));
                    let place = elsewhere.map_or_else(String::new, |directory| format!(" in {}", directory.display()));
                    let fed = call.input().map_or_else(String::new, |prompt| format!(" fed:\n{prompt}\n"));
                    let after = Duration::from(call.deadline().into_inner().since(start)).as_secs();
                    format!("+{after} {}{place}{fed}\n", spoken.collect::<Vec<_>>().join(" "))
                })
                .collect::<Vec<String>>()
                .concat(),
        })
    }
}

#[derive(Debug, thiserror::Error)]
enum Untold {
    #[error("story {story} failed: {failed}")]
    Failed { story: Text, failed: Text },
    #[error("a story's thread panicked")]
    Panicked,
}

impl Story {
    fn joined(running: Vec<thread::ScopedJoinHandle<'_, Result<Text, Untold>>>) -> Vec<Result<Text, Untold>> {
        running
            .into_iter()
            .map(|handle| match handle.join() {
                Ok(told) => told,
                Err(_panicked) => Err(Untold::Panicked),
            })
            .collect()
    }

    fn all() -> Result<Vec<Story>, Failed> {
        Ok(test_failure::cases!(STORIES).map(|stories: Stories| stories)?.story)
    }

    fn shown(&self) -> Result<Text, Failed> {
        let home = Home::new()?;
        home.set(self)?;
        let steps: Vec<String> = self
            .step
            .iter()
            .map(|step| {
                home.appended(&step.append)?;
                let said = home.heard(step);
                let words: Vec<&str> = step.words.iter().map(|word| word.0.as_str()).collect();
                Ok(format!("$ {} < {}\n{said}", words.join(" "), step.input))
            })
            .collect::<Result<_, Failed>>()?;
        let queue = match fs::read_to_string(home.root().0.join(PLACED).join("queue.toml")) {
            Ok(queued) => format!("queue:\n{queued}"),
            Err(_absent) => String::new(),
        };
        let settings = match fs::read_to_string(&home.settings.0) {
            Ok(written) => format!("settings:\n{written}"),
            Err(_absent) => String::new(),
        };
        Ok(Text(format!("## {}\n{}{queue}{settings}\n", self.name, steps.concat())))
    }
}

#[test]
fn every_story_says_what_its_golden_says() -> Result<ExitCode, Failed> {
    let stories = Story::all()?;
    let told: Vec<Result<Text, Untold>> = thread::scope(|scope| {
        let running: Vec<thread::ScopedJoinHandle<'_, Result<Text, Untold>>> = stories
            .iter()
            .map(|story| {
                scope.spawn(move || {
                    story.shown().map_err(|failed| Untold::Failed {
                        story: story.name.clone(),
                        failed: Text(format!("{failed:?}")),
                    })
                })
            })
            .collect();
        Story::joined(running)
    });
    let shown: String = told.into_iter().map(|said| said.map(|text| text.0)).collect::<Result<_, Untold>>()?;
    test_failure::golden!(GOLDEN).checked(shown)
}

mod ports {
    use std::io::Write;
    use std::process::{Command, Output, Stdio};
    use test_failure::Failed;

    use super::words::{Spot, Text};

    #[derive(Debug)]
    pub struct Design;

    impl Design {
        pub fn fed(home: &Spot, at: &Spot, arguments: &[Text], input: &Text) -> Result<Output, Failed> {
            let mut child = Command::new(env!("CARGO_BIN_EXE_design"))
                .env("HOME", &home.0)
                .env("PWD", &at.0)
                .current_dir(&at.0)
                .args(arguments.iter().map(|word| &word.0))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()?;
            child.stdin.take().ok_or("the child's stdin is not piped")?.write_all(input.0.as_bytes())?;
            Ok(child.wait_with_output()?)
        }
    }
}

#[test]
fn the_design_binary_wires_the_real_ports_reads_its_event_from_standard_input_and_lints() -> Result<ExitCode, Failed> {
    let home = TempDir::new()?;
    let place = Spot(home.path().to_path_buf());
    let slug = ProjectSlug::of(&home.path().join(WORKSPACE).to_string_lossy());
    fs::create_dir_all(home.path().join(".claude/projects").join(AsRef::<OsStr>::as_ref(&slug)))?;
    fs::create_dir_all(home.path().join(WORKSPACE))?;
    let edit = r#"{"cwd":"work","hook_event_name":"PreToolUse","session_id":"s","tool_input":{"command":"sed -i x y"},"tool_name":"Bash"}"#;
    let words = |said: &[&str]| said.iter().map(|word| Text((*word).to_owned())).collect::<Vec<Text>>();
    let ran = words(&["--workspace", WORKSPACE, "hook", "pre-tool-use"]);
    let [fed_edit, fed_garbage] =
        [edit, "not json"].map(|input| Design::fed(&place, &place, &ran, &Text(input.to_owned())));
    let [denied, unreadable] = [fed_edit?, fed_garbage?];
    assert_eq!(
        (denied.status.code(), denied.stdout.is_empty(), unreadable.status.code(), unreadable.stdout.is_empty()),
        (Some(0_i32), false, Some(1_i32), true)
    );
    Design::fed(&place, &place, &words(&["--workspace", WORKSPACE, "hook", "--install"]), &Text::default())?;
    let settings = fs::read_to_string(home.path().join(WORKSPACE).join(".claude/settings.local.json"))?;
    let user = fs::metadata(home.path())?.uid();
    let manifest = Spot(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let linted = ["nowhere", "tests/.lint/clean"]
        .map(|root| Design::fed(&place, &manifest, &words(&["lint", root]), &Text::default()));
    let codes = linted.into_iter().map(|run| Ok(run?.status.code())).collect::<Result<Vec<Option<i32>>, Failed>>()?;
    Passed::all([
        Passed::equal(
            &settings.contains(Shown::said(format_args!("--harness \\\"/private/tmp/claude-{user}\\\"")).read()),
            &true,
        ),
        Passed::equal(&codes, &vec![Some(1_i32), Some(0_i32)]),
    ])
}
