use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The binary under test and a scratch directory of its own.
#[derive(Debug)]
pub struct Program {
    binary: PathBuf,
    /// Working directory of every command.
    pub directory: PathBuf,
}

/// What one command did.
#[derive(Debug)]
pub struct Output {
    /// Exit code.
    pub code: Option<i32>,
    /// Standard output.
    pub stdout: String,
    /// Standard error.
    pub stderr: String,
}

impl Program {
    /// Prepare an empty directory for a scenario.
    #[must_use]
    pub fn new(scenario: &str) -> Self {
        let own = std::env::current_exe().expect("this binary has a path");
        let binary = own.with_file_name(format!("sugarscape{}", std::env::consts::EXE_SUFFIX));
        assert!(binary.exists(), "run `cargo build` with the same profile first");
        let name = format!("sugarscape-e2e-{}-{scenario}", std::process::id());
        let directory = std::env::temp_dir().join(name);
        fs::create_dir_all(&directory).expect("a writable temporary directory");
        Self { binary, directory }
    }

    /// Run the binary with default tracing.
    #[must_use]
    pub fn run(&self, args: &[&str]) -> Output {
        let output = Command::new(&self.binary)
            .args(args)
            .current_dir(&self.directory)
            .env_remove("RUST_LOG")
            .output()
            .expect("the binary starts");
        Output {
            code: output.status.code(),
            stdout: String::from_utf8(output.stdout).expect("text"),
            stderr: String::from_utf8(output.stderr).expect("text"),
        }
    }

    /// Run the binary and require success.
    #[must_use]
    pub fn succeed(&self, args: &[&str]) -> Output {
        let output = self.run(args);
        assert_eq!(output.code, Some(0), "{args:?}: {}", output.stderr);
        output
    }

    /// Every file below a directory with its contents, in path order.
    #[must_use]
    pub fn files(&self, below: &str) -> Vec<(PathBuf, Vec<u8>)> {
        let root = self.directory.join(below);
        let (mut files, mut pending) = (Vec::new(), vec![root.clone()]);
        while let Some(directory) = pending.pop() {
            for entry in fs::read_dir(directory).expect("a readable directory") {
                let path = entry.expect("a readable entry").path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    let name = path.strip_prefix(&root).unwrap_or(Path::new("")).to_path_buf();
                    files.push((name, fs::read(&path).expect("a readable file")));
                }
            }
        }
        files.sort();
        files
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        // Keep the evidence of a failed scenario.
        if !std::thread::panicking() {
            let _ = fs::remove_dir_all(&self.directory);
        }
    }
}
