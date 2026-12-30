//! `cargo testbox`, a Cargo alias of this xtask (.cargo/config.toml): runs the tests that run
//! system code in a Podman container, the test box (testbox/README.md).
//!
//! Those tests (the real system, a private bus, Orca and KWin) change the machine they run on, so
//! they refuse to run anywhere else (testbox/inside.rs). This is where they do run: the test
//! binaries are built here, on the host, and only run in the box, which has no network, no
//! capabilities and a read-only root, and sees nothing of the host but those binaries.

use clap::{Parser, Subcommand, ValueEnum};
use serde::Deserialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::{Command, ExitCode, ExitStatus, Stdio},
};
use strum::{Display, EnumIter, EnumString, IntoEnumIterator, IntoStaticStr};

const IMAGE: &str = "localhost/niri-dash-testbox";

/// Runs the tests that run system code in a Podman container, and not on this machine.
///
/// The box has no network, drops every capability, and mounts only the test binaries. Needs
/// podman and cargo.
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

        /// Only the scenarios with this in their name: given to each test program as its filter,
        /// as `cargo test -- <filter>` does.
        #[arg(long)]
        only: Option<String>,
    },

    /// Builds the image only.
    Build,

    /// A shell in the box, with the phases' test binaries in /test, for looking into a failure.
    Shell,
}

/// What `test` runs, by what each needs from the box.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum, Display)]
#[strum(serialize_all = "lowercase")]
enum Phase {
    /// The real system against mocks of NetworkManager, BlueZ and UPower, and the contract every
    /// system keeps (crates/system/tests).
    System,

    /// The dashboard on a private accessibility bus, read by libatspi.
    Atspi,

    /// Orca reading the dashboard, with KWin as its display.
    Orca,

    /// The dashboard started and stopped over and over, as a daemon on KWin.
    Restart,
}

impl Phase {
    fn tests(self) -> impl Iterator<Item = Test> {
        Test::iter().filter(move |t| t.phase() == self)
    }
}

/// A test program the box runs, by its target name in Cargo.toml.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, EnumIter, EnumString, IntoStaticStr, Display)]
#[strum(serialize_all = "lowercase")]
enum Test {
    Live,
    Contract,
    Atspi,
    Orca,
    Restart,
}

impl Test {
    fn package(self) -> Package {
        match self {
            Self::Live | Self::Contract => Package::System,
            Self::Atspi | Self::Orca | Self::Restart => Package::Dash,
        }
    }

    fn phase(self) -> Phase {
        match self {
            Self::Live | Self::Contract => Phase::System,
            Self::Atspi => Phase::Atspi,
            Self::Orca => Phase::Orca,
            Self::Restart => Phase::Restart,
        }
    }

    /// Adds the arguments its program runs with.
    fn args(self, run: &mut Command) {
        // One at a time: each starts the live system, and two share one bus.
        if self == Self::Contract {
            run.arg("--test-threads=1");
        }
    }

    /// The file of the source tree its program reads beside itself.
    fn file(self) -> Option<PathBuf> {
        // Python on purpose: it reads the dashboard through libatspi, the library Orca is built
        // on. The atspi crate's proxies take another path, and theirs ask for an `Nactions`
        // property where the spec's is `NActions`.
        (self == Self::Atspi).then(|| PathBuf::from("tests/atspi_client.py"))
    }

    /// Whether its program runs the `niri-dash` program, staged beside it.
    fn runs_the_program(self) -> bool {
        self == Self::Restart
    }
}

/// The packages the tests are in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter, IntoStaticStr, Display)]
enum Package {
    #[strum(serialize = "niri-dash-system")]
    System,

    #[strum(serialize = "niri-dash")]
    Dash,
}

/// Why the test box couldn't be built or run (a test that fails is not one of these).
#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("no repository above the xtask")]
    NoRoot,

    #[error("running podman: {0}")]
    Podman(#[source] std::io::Error),

    #[error("running cargo: {0}")]
    Cargo(#[source] std::io::Error),

    #[error("building the image: {0}")]
    Image(ExitStatus),

    #[error("building {package}'s tests: {status}")]
    Tests {
        package: Package,
        status: ExitStatus,
    },

    #[error("cargo didn't build the {0} test")]
    NotBuilt(Test),

    #[error("cargo didn't build {0}'s program")]
    NoProgram(Package),

    #[error("{}: {source}", path.display())]
    File {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("{} has no file name", .0.display())]
    NoFileName(PathBuf),
}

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

fn run(command: Action) -> Result<bool, Error> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or(Error::NoRoot)?;
    match command {
        Action::Build => {
            build_image(root)?;
            Ok(true)
        }
        Action::Test { phases, only } => run_phases(root, phases, only),
        Action::Shell => shell(root),
    }
}

fn build_image(root: &Path) -> Result<(), Error> {
    let dir = root.join("testbox");
    let status = Command::new("podman")
        .args(["build", "-q", "-t", IMAGE, "-f"])
        .arg(dir.join("Containerfile"))
        .arg(&dir)
        .stdout(Stdio::null())
        .status()
        .map_err(Error::Podman)?;
    status.success().then_some(()).ok_or(Error::Image(status))
}

/// What cargo tells of an artifact it built (`--message-format=json`), when it is a program.
#[derive(Deserialize)]
struct Artifact {
    target: Target,
    executable: PathBuf,
}

#[derive(Deserialize)]
struct Target {
    name: String,
    kind: Vec<String>,
}

/// What [`build_tests`] built: each test's program, and the package's own program if it has one.
struct Built {
    tests: HashMap<Test, PathBuf>,
    program: Option<PathBuf>,
}

/// Builds `package`'s `tests`, and where each program is.
fn build_tests(root: &Path, package: Package, tests: &[Test]) -> Result<Built, Error> {
    let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    cargo.current_dir(root).args([
        "test",
        "--locked",
        "--no-run",
        "--message-format=json",
        "-p",
        package.into(),
    ]);
    for &test in tests {
        cargo.args(["--test", test.into()]);
    }
    let output = cargo
        .stderr(Stdio::inherit())
        .output()
        .map_err(Error::Cargo)?;
    if !output.status.success() {
        return Err(Error::Tests {
            package,
            status: output.status,
        });
    }
    let mut built = Built {
        tests: HashMap::new(),
        program: None,
    };
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let Ok(Artifact { target, executable }) = serde_json::from_str(line) else {
            continue;
        };
        if target.kind == ["bin"] && target.name == <&str>::from(package) {
            built.program = Some(executable);
        } else if let Ok(test) = target.name.parse::<Test>()
            && target.kind == ["test"]
            && tests.contains(&test)
        {
            built.tests.insert(test, executable);
        }
    }
    match tests.iter().find(|t| !built.tests.contains_key(t)) {
        Some(&missing) => Err(Error::NotBuilt(missing)),
        None => Ok(built),
    }
}

/// The directory the box mounts: the test programs, and the files they read beside themselves.
struct Stage {
    dir: PathBuf,

    /// The name of each test's program in `dir`.
    programs: HashMap<Test, String>,
}

impl Stage {
    /// Builds the `phases`' tests and copies them, and the files they read, into a new stage.
    fn new(root: &Path, phases: &[Phase]) -> Result<Self, Error> {
        let target =
            std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
        let mut stage = Self {
            dir: target.join("testbox-stage"),
            programs: HashMap::new(),
        };
        let _ = std::fs::remove_dir_all(&stage.dir);
        std::fs::create_dir_all(&stage.dir).map_err(|source| Error::File {
            path: stage.dir.clone(),
            source,
        })?;
        // The box's user isn't this one: it needs to read and run what is here.
        set_mode(&stage.dir, 0o755)?;

        let tests: Vec<Test> = phases.iter().flat_map(|p| p.tests()).collect();
        for package in Package::iter() {
            let mine: Vec<Test> = tests
                .iter()
                .copied()
                .filter(|t| t.package() == package)
                .collect();
            if mine.is_empty() {
                continue;
            }
            let built = build_tests(root, package, &mine)?;
            for (test, path) in built.tests {
                // Under the name cargo gave it (`orca-<hash>`), not the test's own: Orca won't
                // start beside another process called `orca` (`pgrep -x orca`), and this would
                // be one.
                let staged = stage.copy(&path, 0o755)?;
                stage.programs.insert(test, staged);
            }
            if mine.iter().any(|t| t.runs_the_program()) {
                // Built for the integration tests, as `cargo test` builds it for them.
                let program = built.program.ok_or(Error::NoProgram(package))?;
                stage.copy(&program, 0o755)?;
            }
        }
        for file in tests.iter().filter_map(|t| t.file()) {
            stage.copy(&root.join(file), 0o644)?;
        }
        Ok(stage)
    }

    /// Copies `from` into the stage under its own name, which it returns, with `mode`.
    fn copy(&self, from: &Path, mode: u32) -> Result<String, Error> {
        let name = from
            .file_name()
            .ok_or_else(|| Error::NoFileName(from.to_path_buf()))?
            .to_string_lossy()
            .into_owned();
        let to = self.dir.join(&name);
        std::fs::copy(from, &to).map_err(|source| Error::File {
            path: from.to_path_buf(),
            source,
        })?;
        set_mode(&to, mode)?;
        Ok(name)
    }

    /// Where a test's program is in the box.
    fn program(&self, test: Test) -> String {
        format!("/test/{}", self.programs[&test])
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn set_mode(path: &Path, mode: u32) -> Result<(), Error> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).map_err(|source| {
        Error::File {
            path: path.to_path_buf(),
            source,
        }
    })
}

/// `podman run` as every box is run: no network, no capabilities, no new privileges, a read-only
/// root with a scratch home, and the test programs mounted read-only.
fn test_boxed(stage: &Stage) -> Command {
    let mut run = Command::new("podman");
    run.args([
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

/// Runs each of the `phases`' tests in a box of its own (every phase if none is named), and
/// tells which failed.
fn run_phases(root: &Path, phases: Vec<Phase>, only: Option<String>) -> Result<bool, Error> {
    let phases = if phases.is_empty() {
        Phase::value_variants().to_vec()
    } else {
        phases
    };
    build_image(root)?;
    let stage = Stage::new(root, &phases)?;
    let mut failed = Vec::new();
    let mut passed = 0;
    for phase in &phases {
        for test in phase.tests() {
            println!("\n== {phase} / {test}");
            let mut run = test_boxed(&stage);
            run.arg(IMAGE).arg(stage.program(test));
            test.args(&mut run);
            run.args(&only);
            if run.status().map_err(Error::Podman)?.success() {
                passed += 1;
            } else {
                failed.push(format!("{phase} / {test}"));
            }
        }
    }
    println!("\ntestbox: {passed} passed, {} failed", failed.len());
    for name in &failed {
        println!("  failed: {name}");
    }
    Ok(failed.is_empty())
}

fn shell(root: &Path) -> Result<bool, Error> {
    build_image(root)?;
    let stage = Stage::new(root, Phase::value_variants())?;
    let status = test_boxed(&stage)
        .args([
            "-it",
            "--entrypoint",
            "/usr/local/bin/mocks.py",
            IMAGE,
            "bash",
        ])
        .status()
        .map_err(Error::Podman)?;
    Ok(status.success())
}
