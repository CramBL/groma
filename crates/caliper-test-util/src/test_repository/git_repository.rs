use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

use crate::CaliperOutput;
use crate::caliper_output::normalize;

const FIXED_GIT_DATE: &str = "2026-01-01T00:00:00Z";

#[derive(Debug)]
pub struct TestRepository {
    directory: TempDir,
    caliper_binary: PathBuf,
}

impl TestRepository {
    #[must_use]
    pub fn new(caliper_binary: impl Into<PathBuf>) -> Self {
        let repository = Self {
            directory: TempDir::with_prefix("caliper-test-").expect("create temporary directory"),
            caliper_binary: caliper_binary.into(),
        };
        repository.git(["init", "--quiet", "--initial-branch=main"]);
        repository
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        self.directory.path()
    }

    pub fn file(&self, relative_path: &str, content: impl AsRef<[u8]>) -> &Self {
        let path = self.path().join(relative_path);
        fs::create_dir_all(path.parent().expect("file path has a parent"))
            .expect("create parent directories");
        fs::write(path, content).expect("write file");
        self
    }

    pub fn delete(&self, relative_path: &str) -> &Self {
        self.git(["rm", "--quiet", relative_path])
    }

    pub fn rename(&self, from_relative_path: &str, to_relative_path: &str) -> &Self {
        if let Some(parent) = Path::new(to_relative_path).parent() {
            fs::create_dir_all(self.path().join(parent)).expect("create parent directories");
        }
        self.git(["mv", from_relative_path, to_relative_path])
    }

    pub fn commit(&self, message: &str) -> &Self {
        self.git(["add", "--all"]);
        self.git(["commit", "--quiet", "--allow-empty", "--message", message])
    }

    pub fn checkout_new_branch(&self, branch: &str) -> &Self {
        self.git(["checkout", "--quiet", "-b", branch])
    }

    pub fn checkout(&self, revision: &str) -> &Self {
        self.git(["checkout", "--quiet", revision])
    }

    pub fn git_config(&self, key: &str, value: &str) -> &Self {
        self.git(["config", key, value])
    }

    pub fn gh_stack_metadata(&self, metadata_json: &str) -> &Self {
        fs::write(self.path().join(".git").join("gh-stack"), metadata_json)
            .expect("write gh-stack metadata");
        self
    }

    pub fn read_normalized_file(&self, relative_path: &str) -> String {
        let content = fs::read_to_string(self.path().join(relative_path)).expect("read file");
        normalize(&content, self.path())
    }

    pub fn caliper<I, S>(&self, arguments: I) -> CaliperOutput
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.caliper_in("", arguments)
    }

    pub fn caliper_in<I, S>(&self, relative_working_directory: &str, arguments: I) -> CaliperOutput
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.run_caliper(relative_working_directory, arguments, &[])
    }

    pub fn caliper_with_environment<I, S>(
        &self,
        arguments: I,
        environment: &[(&str, &str)],
    ) -> CaliperOutput
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.run_caliper("", arguments, environment)
    }

    pub fn rev_parse(&self, revision: &str) -> String {
        let output = Command::new("git")
            .args(["rev-parse", revision])
            .current_dir(self.path())
            .output()
            .expect("run git rev-parse");
        assert!(output.status.success(), "git rev-parse {revision} failed");
        String::from_utf8(output.stdout)
            .expect("revision ids are UTF-8")
            .trim()
            .to_owned()
    }

    fn run_caliper<I, S>(
        &self,
        relative_working_directory: &str,
        arguments: I,
        environment: &[(&str, &str)],
    ) -> CaliperOutput
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let working_directory = self.path().join(relative_working_directory);
        fs::create_dir_all(&working_directory).expect("create working directory");
        let mut command = Command::new(&self.caliper_binary);
        command.args(arguments).current_dir(working_directory);
        for variable in [
            "CALIPER_CONFIG",
            "RUST_LOG",
            "GITHUB_TOKEN",
            "GITHUB_REPOSITORY",
            "GITHUB_API_URL",
        ] {
            command.env_remove(variable);
        }
        command.envs(environment.iter().copied());
        let output = command.output().expect("run caliper");
        CaliperOutput::normalized(output, self.path())
    }

    pub fn git<I, S>(&self, arguments: I) -> &Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let output = Command::new("git")
            .args(arguments)
            .current_dir(self.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Caliper Test")
            .env("GIT_AUTHOR_EMAIL", "caliper-test@example.invalid")
            .env("GIT_AUTHOR_DATE", FIXED_GIT_DATE)
            .env("GIT_COMMITTER_NAME", "Caliper Test")
            .env("GIT_COMMITTER_EMAIL", "caliper-test@example.invalid")
            .env("GIT_COMMITTER_DATE", FIXED_GIT_DATE)
            .output()
            .expect("run git");
        assert!(
            output.status.success(),
            "git failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        self
    }
}
