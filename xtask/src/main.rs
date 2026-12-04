//! `cargo testbox`, a Cargo alias of this xtask (.cargo/config.toml): runs the tests that run
//! system code in a Podman container, the test box (testbox/README.md).
//!
//! Those tests (the real system, a private bus, Orca and KWin) change the machine they run on, so
//! they refuse to run anywhere else (testbox/inside.rs). This is where they do run: the test
//! binaries are built here, on the host, and only run in the box, which has no network, no
//! capabilities and a read-only root, and sees nothing of the host but those binaries.

use clap::{Parser, Subcommand, ValueEnum};
use std::{
    path::{Path, PathBuf},
    process::{Command, ExitCode, ExitStatus, Stdio},
};

const IMAGE: &str = "localhost/niri-dash-testbox";

/// Runs the tests that run system code in a Podman container, and not on this machine.
///
/// The box has no network, drops every capability, and mounts only the test binaries. Needs
/// podman (CONTAINER_ENGINE picks another) and cargo.
#[derive(Parser)]
#[command(bin_name = "cargo testbox")]
struct Cli {
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Builds the image and the test binaries, and runs the phases, each test in a box of its own.
    /// Every phase if none is named.
    Test {
        phases: Vec<Phase>,

        /// Only the scenarios of the `system` phase's `live` test with this in their name.
        #[arg(long)]
        only: Option<String>,
    },

    /// Builds the image only.
    Build,

    /// A shell in the box, with the phases' test binaries in /test, for looking into a failure.
    Shell,
}

/// What `test` runs, by what each needs from the box.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Phase {
    /// The real system against mocks of NetworkManager, BlueZ and UPower, and the contract every
    /// system keeps (crates/system/tests).
    System,

    /// The dashboard on a private accessibility bus, read by libatspi.
    Atspi,

    /// Orca reading the dashboard, with KWin as its display.
    Orca,
}

/// A test program: the package it is in, its name, the arguments it is run with, and the files
/// of the source tree it reads beside itself.
// TODO: every 'static in the codebase is a hint that something is wrong in the design.
// If information is statically known, then maybe it can be an enumeration (of every 'static string value used, which must be a closed set).
// Usually, it can be fixed by enum, or by removing code in general, or by loading from a file.
// The same goes for not explicit 'static str, but just string literals strewn about.
// When having replaced a static str with an enum, look for follow-up refactorings which have then become feasible. Strum, derive_more, etc.
struct Test {
    package: &'static str,
    name: &'static str,
    args: &'static [&'static str],
    files: &'static [&'static str],
}

impl Phase {
    fn tests(self) -> &'static [Test] {
        match self {
            Self::System => &[
                Test {
                    package: "niri-dash-system",
                    name: "live",
                    args: &[],
                    files: &[],
                },
                // One at a time: each starts the live system, and two share one bus.
                Test {
                    package: "niri-dash-system",
                    name: "contract",
                    args: &["--test-threads=1"],
                    files: &[],
                },
            ],
            Self::Atspi => &[Test {
                package: "niri-dash",
                name: "atspi",
                args: &[],
                // consider taking the atspi_client into rust, if possible.
                files: &["tests/atspi_client.py"],
            }],
            Self::Orca => &[Test {
                package: "niri-dash",
                name: "orca",
                args: &[],
                files: &[],
            }],
        }
    }

    fn name(self) -> String {
        self.to_possible_value()
            .map(|v| v.get_name().to_string())
            .unwrap_or_default()
    }
}

/// Why the test box couldn't be built or run (a test that fails is not one of these).
#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("no repository above the xtask")]
    NoRoot,

    #[error("running {program}: {source}")]
    Run {
        // TODO: but if it has to be a string, then keep it. And store the full command invocation.
        program: String,
        #[source]
        source: std::io::Error,
    },

    #[error("building the image: {0}")]
    Image(ExitStatus),

    #[error("building {package}'s tests: {status}")]
    Tests {
        // TODO: fine here and simile.
        package: &'static str,
        status: ExitStatus,
    },

    // TODO: try making the test cases part of an enum; see if you like the results. Strings are pretty broad, for their flexibility.
    #[error("cargo didn't build the {0} test")]
    NotBuilt(&'static str),

    #[error("{}: {source}", path.display())]
    File {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("{} has no file name", .0.display())]
    NoFileName(PathBuf),
}

impl Error {
    /// Running `program` failed: `map_err(Error::run(program))`.
    // TODO: returning a function like this is not required here.
    // And similar.
    fn run(program: &str) -> impl FnOnce(std::io::Error) -> Error {
        move |source| Error::Run {
            program: program.to_string(),
            source,
        }
    }

    /// Something done to the file at `path` failed: `map_err(Error::file(path))`.
    fn file(path: &Path) -> impl FnOnce(std::io::Error) -> Error {
        move |source| Error::File {
            path: path.to_path_buf(),
            source,
        }
    }
}

// TODO: type aliases like this hurt local reasoning. Better to unfold them.
type Result<T, E = Error> = std::result::Result<T, E>;

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(why) => {
            eprintln!("cargo testbox: {why}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Action) -> Result<bool> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or(Error::NoRoot)?
        .to_path_buf();
    // TODO: also extract these constants for env vars.
    let engine = std::env::var("CONTAINER_ENGINE").unwrap_or_else(|_| "podman".into());
    match command {
        Action::Build => {
            build_image(&engine, &root)?;
            Ok(true)
        }
        Action::Test { phases, only } => test(&engine, &root, phases, only),
        Action::Shell => shell(&engine, &root),
    }
}

fn build_image(engine: &str, root: &Path) -> Result<()> {
    let dir = root.join("testbox");
    let status = Command::new(engine)
        .args(["build", "-q", "-t", IMAGE, "-f"])
        .arg(dir.join("Containerfile"))
        .arg(&dir)
        .stdout(Stdio::null())
        .status()
        .map_err(Error::run(engine))?;
    status.success().then_some(()).ok_or(Error::Image(status))
}

/// Builds `package`'s test targets `names`, and where each program is.
fn build_tests(
    root: &Path,
    package: &'static str,
    names: &[&'static str],
) -> Result<Vec<(String, PathBuf)>> {
    let mut cargo = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    cargo.current_dir(root).args([
        "test",
        "--locked",
        "--no-run",
        "--message-format=json",
        "-p",
        package,
    ]);
    for name in names {
        cargo.args(["--test", name]);
    }
    let output = cargo
        .stderr(Stdio::inherit())
        .output()
        // TODO: perhaps, introduce error enum constants; we don't run that many subprograms.
        // And it is not that useful to abstract over the program where the run errored at.
        // The container engine is fine to be hardcoded to `podman`, not overridable via env vars.
        .map_err(Error::run("cargo"))?;
    if !output.status.success() {
        return Err(Error::Tests {
            package,
            status: output.status,
        });
    }
    let mut found = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let Ok(message) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let (Some(name), Some(path)) = (
            message["target"]["name"].as_str(),
            message["executable"].as_str(),
        ) else {
            continue;
        };
        let is_test = message["target"]["kind"]
            .as_array()
            .is_some_and(|k| k.iter().any(|k| k == "test"));
        if is_test && names.contains(&name) {
            found.push((name.to_string(), PathBuf::from(path)));
        }
    }
    for name in names {
        if !found.iter().any(|(n, _)| n == name) {
            return Err(Error::NotBuilt(name));
        }
    }
    Ok(found)
}

/// The directory the box mounts: the test programs, and the files they read beside themselves.
struct Stage {
    dir: PathBuf,
    /// Each test's name, and the name of its program in `dir`.
    programs: Vec<(String, String)>,
}

impl Stage {
    fn new(root: &Path) -> Result<Self> {
        let target =
            std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
        let dir = target.join("testbox-stage");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(Error::file(&dir))?;
        // The box's user isn't this one: it needs to read and run what is here.
        set_mode(&dir, 0o755)?;
        Ok(Self {
            dir,
            programs: Vec::new(),
        })
    }

    /// Where a test's program is in the box.
    fn program(&self, test: &Test) -> String {
        let staged = self
            .programs
            .iter()
            .find(|(name, _)| name == test.name)
            .map_or(test.name, |(_, staged)| staged);
        format!("/test/{staged}")
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn set_mode(path: &Path, mode: u32) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).map_err(Error::file(path))
}

fn stage_tests(root: &Path, phases: &[Phase]) -> Result<Stage> {
    let mut stage = Stage::new(root)?;
    let tests: Vec<&Test> = phases.iter().flat_map(|p| p.tests()).collect();
    // TODO: these identifiers should be an enum.
    for package in ["niri-dash-system", "niri-dash"] {
        let mine: Vec<&Test> = tests
            .iter()
            .copied()
            .filter(|t| t.package == package)
            .collect();
        if mine.is_empty() {
            continue;
        }
        // TODO: a lot of the churn here comes from a bunch of needless references in the input, which are then anyway parsed and allocated here.
        // Instead, use the types straight away and allocate the structure directly (less 'static, less references).
        // Overall, the xtask files should _read like python_, not necessarily by using python-isms, but by being direct, short, and simple.
        // Use this as the improvement metric for your refactorings.
        let names: Vec<&str> = mine.iter().map(|t| t.name).collect();
        for (name, path) in build_tests(root, package, &names)? {
            // Under the name cargo gave it (`orca-<hash>`), not the test's own: Orca won't start
            // beside another process called `orca` (`pgrep -x orca`), and this would be one.
            let staged = path
                .file_name()
                .map_or_else(|| name.clone(), |n| n.to_string_lossy().into_owned());
            let to = stage.dir.join(&staged);
            std::fs::copy(&path, &to).map_err(Error::file(&path))?;
            set_mode(&to, 0o755)?;
            stage.programs.push((name, staged));
        }
    }
    for file in tests.iter().flat_map(|t| t.files) {
        let from = root.join(file);
        let to = stage.dir.join(
            from.file_name()
                .ok_or_else(|| Error::NoFileName(from.clone()))?,
        );
        std::fs::copy(&from, &to).map_err(Error::file(&from))?;
        set_mode(&to, 0o644)?;
    }
    Ok(stage)
}

/// `podman run` as every box is run: no network, no capabilities, no new privileges, a read-only
/// root with a scratch home, and the test programs mounted read-only.
fn test_boxed(engine: &str, stage: &Stage) -> Command {
    let mut run = Command::new(engine);
    run.args([
        // TODO: here, string literals are fine.
        "run",
        "--rm",
        "--network=none",
        "--cap-drop=all",
        "--security-opt=no-new-privileges",
        "--read-only",
        "--mount=type=tmpfs,destination=/home/box,tmpfs-mode=1777",
        "-v",
    ])
    .arg(format!("{}:/test:ro,Z", stage.dir.display()));
    run
}

// TODO: rename: test is too generic.
fn test(engine: &str, root: &Path, phases: Vec<Phase>, only: Option<String>) -> Result<bool> {
    let phases = if phases.is_empty() {
        Phase::value_variants().to_vec()
    } else {
        phases
    };
    build_image(engine, root)?;
    let stage = stage_tests(root, &phases)?;
    let mut failed = Vec::new();
    let mut passed = 0;
    for phase in &phases {
        for test in phase.tests() {
            println!("\n== {} / {}", phase.name(), test.name);
            let mut run = test_boxed(engine, &stage);
            if let Some(only) = &only {
                // TODO: all the NIRI_DASH_... should perhaps become part of niri-dash-locations crate, all env vars in one place?
                run.args(["-e", &format!("NIRI_DASH_SYSTEM_ONLY={only}")]);
            }
            let status = run
                .arg(IMAGE)
                .arg(stage.program(test))
                .args(test.args)
                .status()
                .map_err(Error::run(engine))?;
            if status.success() {
                passed += 1;
            } else {
                failed.push(format!("{} / {}", phase.name(), test.name));
            }
        }
    }
    println!("\ntestbox: {passed} passed, {} failed", failed.len());
    for name in &failed {
        println!("  failed: {name}");
    }
    Ok(failed.is_empty())
}

fn shell(engine: &str, root: &Path) -> Result<bool> {
    build_image(engine, root)?;
    let stage = stage_tests(root, Phase::value_variants())?;
    let status = test_boxed(engine, &stage)
        .args([
            "-it",
            "--entrypoint",
            "/usr/local/bin/mocks.py",
            IMAGE,
            "bash",
        ])
        .status()
        .map_err(Error::run(engine))?;
    Ok(status.success())
}
