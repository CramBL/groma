use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

use crate::GromaOutput;
use crate::groma_output::normalize;

const FIXED_GIT_DATE: &str = "2026-01-01T00:00:00Z";

#[derive(Debug)]
pub struct TestRepository {
    directory: TempDir,
    groma_binary: PathBuf,
}

impl TestRepository {
    #[must_use]
    pub fn new(groma_binary: impl Into<PathBuf>) -> Self {
        let repository = Self {
            directory: TempDir::with_prefix("groma-test-").expect("create temporary directory"),
            groma_binary: groma_binary.into(),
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

    pub fn groma<I, S>(&self, arguments: I) -> GromaOutput
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.groma_in("", arguments)
    }

    /// Runs `groma dry-run` with colors off.
    pub fn dry_run(&self) -> GromaOutput {
        self.groma(["dry-run", "--color", "never"])
    }

    /// Runs `groma dry-run` as JSON.
    pub fn dry_run_json(&self) -> GromaOutput {
        self.groma(["dry-run", "--format", "json"])
    }

    /// [`Self::dry_run`] against `base`.
    pub fn dry_run_from(&self, base: &str) -> GromaOutput {
        self.groma(["dry-run", "--color", "never", "--base", base])
    }

    /// [`Self::dry_run_json`] against `base`.
    pub fn dry_run_json_from(&self, base: &str) -> GromaOutput {
        self.groma(["dry-run", "--format", "json", "--base", base])
    }

    /// Runs `groma validate-config`.
    pub fn validate_config(&self) -> GromaOutput {
        self.groma(["validate-config"])
    }

    pub fn groma_in<I, S>(&self, relative_working_directory: &str, arguments: I) -> GromaOutput
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.run_groma(relative_working_directory, arguments, &[])
    }

    pub fn groma_with_environment<I, S>(
        &self,
        arguments: I,
        environment: &[(&str, &str)],
    ) -> GromaOutput
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.run_groma("", arguments, environment)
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

    fn run_groma<I, S>(
        &self,
        relative_working_directory: &str,
        arguments: I,
        environment: &[(&str, &str)],
    ) -> GromaOutput
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let working_directory = self.path().join(relative_working_directory);
        fs::create_dir_all(&working_directory).expect("create working directory");
        let mut command = Command::new(&self.groma_binary);
        command.args(arguments).current_dir(working_directory);
        for variable in [
            "GROMA_CONFIG",
            "RUST_LOG",
            "GITHUB_TOKEN",
            "GITHUB_REPOSITORY",
            "GITHUB_API_URL",
            "BASE_REF",
            "HEAD_SHA",
            "PULL_REQUEST_NUMBER",
        ] {
            command.env_remove(variable);
        }
        command.envs(environment.iter().copied());
        let output = command.output().expect("run groma");
        GromaOutput::normalized(output, self.path())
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
            .env("GIT_AUTHOR_NAME", "Groma Test")
            .env("GIT_AUTHOR_EMAIL", "groma-test@example.invalid")
            .env("GIT_AUTHOR_DATE", FIXED_GIT_DATE)
            .env("GIT_COMMITTER_NAME", "Groma Test")
            .env("GIT_COMMITTER_EMAIL", "groma-test@example.invalid")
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
