//! Loading and saving profile files, and Your profiles (UI redesign
//! phase 6).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use logsy_parser::{BuiltinProfile, ProfileLimits, copy_profile_text};

use crate::{
    ProfileFileStage, ReadingChoice, SourceStage, UpdateSignal, Workbench, WorkbenchConfig,
};

/// A hit means that something never happens, not that the machine is slow.
const DEADLINE: Duration = Duration::from_secs(60);

fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

struct Bench {
    folder: PathBuf,
    workbench: Workbench,
}

impl Bench {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "logsy-app-profile-files-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir_all(&folder));
        let signal = Arc::new(UpdateSignal::new(|| {}));
        let workbench = must(Workbench::start(WorkbenchConfig::default(), signal));
        Self { folder, workbench }
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.folder.join(name);
        must(fs::write(&path, text));
        path
    }

    /// The stage of the last load or save once it has ended.
    fn ended(&mut self) -> ProfileFileStage {
        let started = Instant::now();
        loop {
            self.workbench.poll();
            let stage = self
                .workbench
                .profile_file()
                .map(|status| status.stage.clone());
            match stage {
                Some(ProfileFileStage::Working) | None => {}
                Some(stage) => return stage,
            }
            assert!(started.elapsed() < DEADLINE, "never ends");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn load(&mut self, path: &Path) -> ProfileFileStage {
        self.workbench.load_profile_file(path.to_owned());
        self.ended()
    }

    fn names(&self) -> Vec<String> {
        let yours = self.workbench.your_profiles();
        yours.all().iter().map(|one| one.name.clone()).collect()
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn copy_named(builtin: BuiltinProfile, name: &str) -> String {
    let copy = must(copy_profile_text(builtin.text(), &ProfileLimits::default()));
    let from = format!(
        "Copy of {}",
        must(builtin.load(&ProfileLimits::default())).name()
    );
    copy.replace(&from, name)
}

fn failed(stage: &ProfileFileStage) -> &str {
    match stage {
        ProfileFileStage::Failed(why) => why,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_good_file_joins_your_profiles_with_the_file_it_came_from() {
    let mut bench = Bench::new();
    let text = copy_named(BuiltinProfile::GenericTextUtc, "Store application log");
    let path = bench.file("store.toml", &text);
    let stage = bench.load(&path);
    let ProfileFileStage::Loaded(profile) = stage else {
        panic!("{stage:?}");
    };
    assert_eq!(profile.name, "Store application log");
    assert_eq!(profile.text, text);
    assert_eq!(profile.file, Some(path));
    assert_eq!(bench.names(), ["Store application log"]);
}

#[test]
fn a_bad_file_is_refused_with_its_key_and_nothing_else_changes() {
    let mut bench = Bench::new();
    let good = bench.file("good.toml", &copy_named(BuiltinProfile::Log4j, "Mine"));
    bench.load(&good);
    let long = format!("# {}\n", "x".repeat(64 * 1024));
    let no_group =
        copy_named(BuiltinProfile::GenericText, "Mine 2").replace("(?<severity>", "(?<level>");
    for (name, text, says) in [
        ("long.toml", long.as_str(), "65"),
        ("broken.toml", "schema_version = 1\nname = ", "line 2"),
        ("group.toml", no_group.as_str(), "`severity.pattern`"),
    ] {
        let path = bench.file(name, text);
        let stage = bench.load(&path);
        let why = failed(&stage);
        assert!(why.starts_with("Not loaded: "), "{why}");
        assert!(why.contains(says), "{name}: {why}");
    }
    let stage = bench.load(&bench.folder.join("missing.toml"));
    let why = failed(&stage);
    assert!(why.contains("missing.toml"), "{why}");
    assert_eq!(bench.names(), ["Mine"]);
}

#[test]
fn save_as_writes_a_new_file_and_never_replaces_one() {
    let mut bench = Bench::new();
    let text = copy_named(BuiltinProfile::JsonLines, "Mine");
    let path = bench.folder.join("mine.toml");
    bench
        .workbench
        .save_profile_file(path.clone(), text.clone());
    assert!(matches!(bench.ended(), ProfileFileStage::Saved(_)));
    assert_eq!(must(fs::read_to_string(&path)), text);
    assert_eq!(bench.names(), ["Mine"]);
    let other = copy_named(BuiltinProfile::JsonLines, "Other");
    bench.workbench.save_profile_file(path.clone(), other);
    let stage = bench.ended();
    let why = failed(&stage);
    assert!(why.contains("never overwrites"), "{why}");
    assert_eq!(must(fs::read_to_string(&path)), text, "the file is kept");
    // A text the engine refuses is not written.
    let refused = bench.folder.join("refused.toml");
    bench
        .workbench
        .save_profile_file(refused.clone(), "schema_version = 1\n".to_owned());
    let stage = bench.ended();
    assert!(failed(&stage).contains("`name`"), "{stage:?}");
    assert!(!refused.exists());
}

#[test]
fn the_answer_to_a_load_before_the_last_one_is_dropped() {
    let mut bench = Bench::new();
    let first = bench.file("first.toml", &copy_named(BuiltinProfile::Log4j, "First"));
    let last = bench.file("last.toml", &copy_named(BuiltinProfile::Log4j, "Last"));
    for _ in 0..20 {
        bench.workbench.load_profile_file(first.clone());
        bench.workbench.load_profile_file(last.clone());
        let stage = bench.ended();
        let ProfileFileStage::Loaded(profile) = stage else {
            panic!("{stage:?}");
        };
        assert_eq!(profile.name, "Last");
        // Whatever the first one answers later says nothing more.
        std::thread::sleep(Duration::from_millis(2));
        bench.workbench.poll();
        let now = bench
            .workbench
            .profile_file()
            .map(|status| status.path.clone());
        assert_eq!(now, Some(last.clone()));
    }
}

#[test]
fn a_profile_a_source_is_read_with_is_one_of_yours() {
    let mut bench = Bench::new();
    let log = bench.file("app.log", "2026-03-01 09:15:00.000Z INFO a\n");
    must(bench.workbench.session_mut().open(&log));
    let source = bench.workbench.session().sources()[0].id();
    let started = Instant::now();
    while !matches!(
        bench
            .workbench
            .session()
            .source(source)
            .map(|one| one.stage()),
        Some(SourceStage::Open(_))
    ) {
        bench.workbench.poll();
        assert!(started.elapsed() < DEADLINE);
        std::thread::sleep(Duration::from_millis(1));
    }
    let choice = ReadingChoice {
        profile: Some(copy_named(BuiltinProfile::GenericTextUtc, "Brought back")),
        ..ReadingChoice::default()
    };
    must(bench.workbench.set_reading(source, choice));
    assert_eq!(bench.names(), ["Brought back"]);
    let mut builtin = ReadingChoice::default();
    builtin.set_builtin(Some(BuiltinProfile::GenericTextUtc));
    must(bench.workbench.set_reading(source, builtin));
    assert!(bench.names().is_empty(), "a built-in is not one of yours");
}
