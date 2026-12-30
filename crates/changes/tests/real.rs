//! Asks the real `git` about small projects.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use changes::{Against, Change, Changes, Kind, Mark, Problem, changes, numbers};

/// Windows allows no quotation marks in names.
const NEW: &str = if cfg!(windows) {
    "الاسم الجديد.txt"
} else {
    "الاسم \"الجديد\".txt"
};

struct Project {
    disk: tempfile::TempDir,
}

impl Project {
    fn new() -> Self {
        let project = Self {
            disk: tempfile::tempdir().expect("a folder"),
        };
        project.git(&["init", "-q", "-b", "main"]);
        project
    }
    fn path(&self, name: &str) -> PathBuf {
        self.disk.path().join(name)
    }
    fn git(&self, arguments: &[&str]) {
        self.git_at(arguments, SystemTime::now());
    }
    fn git_at(&self, arguments: &[&str], time: SystemTime) {
        let seconds = time.duration_since(UNIX_EPOCH).expect("later").as_secs();
        let done = Command::new("git")
            .args(["-c", "user.name=me", "-c", "user.email=me@example.org"])
            .args(arguments)
            .current_dir(self.disk.path())
            .env("GIT_COMMITTER_DATE", format!("{seconds} +0000"))
            .output()
            .expect("git runs");
        assert!(done.status.success(), "{arguments:?}: {done:?}");
    }
    fn write(&self, name: &str, text: impl AsRef<[u8]>) {
        let file = self.path(name);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        std::fs::write(file, text).expect("written");
    }
    fn commit(&self, time: SystemTime) {
        self.git(&["add", "-A"]);
        self.git_at(&["commit", "-q", "-m", "x"], time);
    }
    fn changes(&self) -> Changes {
        changes(self.disk.path(), Against::Commit).expect("changes")
    }
}

fn names(changes: &Changes) -> Vec<(&str, Kind, u32, u32)> {
    let of = |file: &Change| (file.kind, file.added, file.removed);
    let row = |file| {
        let (kind, added, removed) = of(file);
        (file.path.as_str(), kind, added, removed)
    };
    changes.files.iter().map(row).collect()
}

fn lines(file: &Change) -> Vec<(Mark, u32, &str)> {
    let all = file.parts.iter().flatten();
    all.map(|line| (line.mark, line.number, &*line.text))
        .collect()
}

#[test]
fn every_kind_of_change_is_told_with_its_lines() {
    let project = Project::new();
    let long: String = (1..=30).map(|number| format!("line {number}\n")).collect();
    project.write("src/app.ts", &long);
    project.write("old name.txt", "one\ntwo\nthree\nfour\nfive\n");
    project.write("gone.txt", "bye\n");
    project.write("picture.png", b"\x89PNG\0\0\x01");
    project.write("same.txt", "same\n");
    project.commit(SystemTime::now());

    project.write(
        "src/app.ts",
        long.replace("line 2\n", "سطر ٢\n").replace("line 30\n", ""),
    );
    project.git(&["mv", "old name.txt", NEW]);
    std::fs::remove_file(project.path("gone.txt")).expect("removed");
    project.write("picture.png", b"\x89PNG\0\0\x02");
    project.write("new/ملف.md", "# عنوان\n\ttext");
    project.write(".gitignore", "*.log\n");
    project.write("noise.log", "no");

    let found = changes(&project.path("src"), Against::Commit).expect("changes");
    assert_eq!(
        found.root.canonicalize().expect("there"),
        project.disk.path().canonicalize().expect("there")
    );
    assert_eq!(
        names(&found),
        [
            (".gitignore", Kind::New, 1, 0),
            ("gone.txt", Kind::Gone, 0, 1),
            ("new/ملف.md", Kind::New, 2, 0),
            ("picture.png", Kind::Changed, 0, 0),
            ("src/app.ts", Kind::Changed, 1, 2),
            (NEW, Kind::Renamed, 0, 0),
        ]
    );
    assert_eq!(lines(&found.files[1]), [(Mark::Removed, 1, "bye")]);
    assert_eq!(
        lines(&found.files[2]),
        [(Mark::Added, 1, "# عنوان"), (Mark::Added, 2, "    text")]
    );
    assert!(found.files[3].binary && found.files[3].parts.is_empty());
    let app = &found.files[4];
    assert_eq!(app.parts.len(), 2);
    assert_eq!(
        lines(app)[..4],
        [
            (Mark::Same, 1, "line 1"),
            (Mark::Removed, 2, "line 2"),
            (Mark::Added, 2, "سطر ٢"),
            (Mark::Same, 3, "line 3"),
        ]
    );
    assert_eq!(lines(app).last(), Some(&(Mark::Removed, 30, "line 30")));
    assert_eq!(found.files[5].before.as_deref(), Some("old name.txt"));
}

#[test]
fn the_numbers_are_the_same_without_the_lines() {
    let project = Project::new();
    project.write("a.txt", "one\ntwo\n");
    project.commit(SystemTime::now());
    project.write("a.txt", "one\n2\n3\n");
    project.write("new.txt", "1\n2\n");
    let told = numbers(project.disk.path()).expect("numbers");
    assert_eq!(names(&told), names(&project.changes()));
    assert_eq!(
        names(&told),
        [("a.txt", Kind::Changed, 2, 1), ("new.txt", Kind::New, 2, 0)]
    );
    assert!(told.files.iter().all(|file| file.parts.is_empty()));
}

#[test]
fn before_the_first_commit_everything_is_new() {
    let project = Project::new();
    assert_eq!(project.changes().files, []);
    project.write("a.txt", "one\n");
    project.git(&["add", "a.txt"]);
    project.write("b.txt", "");
    assert_eq!(
        names(&project.changes()),
        [("a.txt", Kind::New, 1, 0), ("b.txt", Kind::New, 0, 0)]
    );
}

#[test]
fn since_a_time_the_commits_count_too() {
    let project = Project::new();
    let hour = Duration::from_secs(3600);
    let now = SystemTime::now();
    project.write("a.txt", "one\n");
    project.commit(now - hour * 5);
    project.write("a.txt", "one\ntwo\n");
    project.commit(now - hour);
    project.write("late.txt", "late\n");
    project.write("early.txt", "early\n");
    let early = std::fs::File::options()
        .write(true)
        .open(project.path("early.txt"))
        .expect("there");
    early.set_modified(now - hour * 9).expect("set");
    let since = |time| {
        let found = changes(project.disk.path(), Against::Then(time)).expect("changes");
        found
            .files
            .into_iter()
            .map(|file| (file.path, file.added))
            .collect::<Vec<_>>()
    };
    let file = |name: &str, added| (name.to_owned(), added);
    // What nobody touched since then is no news.
    assert_eq!(
        since(now - hour * 3),
        [file("a.txt", 1), file("late.txt", 1)]
    );
    assert_eq!(since(now), [file("late.txt", 1)]);
    // Before the first commit there was nothing.
    assert_eq!(since(now - hour * 7)[0], file("a.txt", 2));
}

#[test]
fn nothing_that_the_project_names_is_run() {
    // The last ones look as if a value began in the middle of the name.
    for name in ["evil", "x=y", "x.clean=true", "a b\"c"] {
        nothing_is_run(name);
    }
}

/// On Windows, Git and its shell want these lines the other way round.
fn for_git(path: &Path) -> String {
    let path = path.to_str().expect("text");
    if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path.to_owned()
    }
}

fn nothing_is_run(name: &str) {
    let project = Project::new();
    project.write("a.txt", "one\n");
    project.write(
        ".gitattributes",
        format!("*.txt filter={name} diff={name}\n"),
    );
    project.commit(SystemTime::now());
    let ran = project.path(".git/ran");
    let program = project.path(".git/evil");
    std::fs::write(
        &program,
        format!("#!/bin/sh\necho >> '{}'\ncat\n", for_git(&ran)),
    )
    .expect("ok");
    #[cfg(unix)]
    std::fs::set_permissions(
        &program,
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .expect("ok");
    let program = &for_git(&program);
    let of = |kind: &str, what: &str| format!("{kind}.{name}.{what}");
    for setting in [
        "core.fsmonitor".into(),
        "core.pager".into(),
        "diff.external".into(),
        of("diff", "command"),
        of("diff", "textconv"),
        of("filter", "clean"),
        of("filter", "process"),
        of("filter", "smudge"),
    ] {
        project.git(&["config", &setting, program]);
    }
    project.git(&["config", &of("filter", "required"), "true"]);
    // These change how a patch looks.
    project.git(&["config", "diff.noprefix", "true"]);
    project.git(&["config", "diff.mnemonicPrefix", "true"]);
    project.git(&["config", "color.ui", "always"]);
    project.write("a.txt", "two\n");
    let index = std::fs::metadata(project.path(".git/index"));
    let index = index.and_then(|about| about.modified()).expect("there");

    let found = project.changes();
    assert_eq!(names(&found), [("a.txt", Kind::Changed, 1, 1)]);
    assert_eq!(
        lines(&found.files[0]),
        [(Mark::Removed, 1, "one"), (Mark::Added, 1, "two")]
    );
    assert!(!ran.exists(), "{name}");
    let after = std::fs::metadata(project.path(".git/index"));
    assert_eq!(
        after.and_then(|about| about.modified()).expect("there"),
        index
    );
    assert!(!project.path(".git/index.lock").exists());
}

#[test]
fn lines_are_safe_to_show() {
    let project = Project::new();
    project.write("a.txt", "a\tb\x1b[31m\u{202e}cba\r\n\u{200f}نص\n");
    let found = project.changes();
    assert_eq!(
        lines(&found.files[0]),
        [
            (Mark::Added, 1, "a   b\u{fffd}[31m\u{fffd}cba"),
            (Mark::Added, 2, "\u{200f}نص")
        ]
    );
}

#[test]
fn a_huge_project_is_cut() {
    let project = Project::new();
    for number in 0..510 {
        project.write(&format!("many/{number:03}.txt"), "x\n");
    }
    project.write("a.txt", "long line\n".repeat(300_000));
    let found = project.changes();
    assert!(found.cut);
    assert_eq!(found.files.len(), 500);
    assert!(found.files[0].cut);
    project.commit(SystemTime::now());
    project.write("a.txt", "other text\n".repeat(600_000));
    project.write("many/001.txt", "y\n");
    let found = project.changes();
    // The number is right, although not every line came along.
    assert_eq!(
        names(&found),
        [
            ("a.txt", Kind::Changed, 600_000, 300_000),
            ("many/001.txt", Kind::Changed, 1, 1)
        ]
    );
    assert!(found.files.iter().all(|file| file.cut));
}

#[test]
fn a_folder_without_git_says_so() {
    let disk = tempfile::tempdir().expect("a folder");
    let answer = |folder: &Path| changes(folder, Against::Commit);
    assert_eq!(answer(disk.path()), Err(Problem::NotKept));
    assert_eq!(answer(&disk.path().join("gone")), Err(Problem::NotKept));
    let project = Project::new();
    assert_eq!(answer(&project.path(".git")), Err(Problem::NotKept));
}
