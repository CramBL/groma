use std::fmt;
use std::path::Path;
use std::process::Output;
use std::sync::LazyLock;

use regex::Regex;

static SOURCE_LOCATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r" @ [\w/.-]+\.rs:\d+:\d+").expect("valid regex"));
static GENERATED_AT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""generated_at": "[^"]+""#).expect("valid regex"));

pub(crate) fn normalize(text: &str, repository_root: &Path) -> String {
    let repository_root = repository_root.to_str().expect("temporary paths are UTF-8");
    let text = text.replace(repository_root, "[REPOSITORY]");
    let text = SOURCE_LOCATION.replace_all(&text, " @ [source location]");
    GENERATED_AT
        .replace_all(&text, r#""generated_at": "[timestamp]""#)
        .into_owned()
}

#[derive(Debug)]
pub struct GromaOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl GromaOutput {
    pub(crate) fn normalized(
        Output {
            status,
            stdout,
            stderr,
        }: Output,
        repository_root: &Path,
    ) -> Self {
        let normalize =
            |bytes: Vec<u8>| normalize(&String::from_utf8_lossy(&bytes), repository_root);
        Self {
            exit_code: status.code().expect("groma exits with a code"),
            stdout: normalize(stdout),
            stderr: normalize(stderr),
        }
    }
}

impl GromaOutput {
    pub fn json_string(&self, json_pointer: &str) -> String {
        assert_eq!(self.exit_code, 0, "groma failed:\n{self}");
        let json: serde_json::Value =
            serde_json::from_str(&self.stdout).expect("groma printed JSON");
        json.pointer(json_pointer)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_else(|| panic!("no string at {json_pointer} in:\n{self}"))
            .to_owned()
    }
}

impl GromaOutput {
    pub fn json_pretty(&self, json_pointer: &str) -> String {
        assert_eq!(self.exit_code, 0, "groma failed:\n{self}");
        let json: serde_json::Value =
            serde_json::from_str(&self.stdout).expect("groma printed JSON");
        let value = json
            .pointer(json_pointer)
            .unwrap_or_else(|| panic!("nothing at {json_pointer} in:\n{self}"));
        serde_json::to_string_pretty(value).expect("JSON values serialize")
    }
}

impl GromaOutput {
    /// The names of every label groma wants on the review, in the order it lists them.
    pub fn desired_labels(&self) -> Vec<String> {
        let labels: Vec<serde_json::Value> =
            serde_json::from_str(&self.json_pretty("/evaluation/desired_labels"))
                .expect("desired labels are a list");
        labels
            .iter()
            .filter_map(|label| label.get("name")?.as_str())
            .map(str::to_owned)
            .collect()
    }
}

impl GromaOutput {
    /// The crate, Python and TypeScript package labels in a JSON report.
    pub fn package_labels(&self) -> Vec<String> {
        let labels: Vec<serde_json::Value> =
            serde_json::from_str(&self.json_pretty("/evaluation/desired_labels"))
                .expect("desired labels are a list");
        labels
            .iter()
            .filter_map(|label| label.get("name")?.as_str())
            .filter(|name| {
                name.starts_with("crate:") || name.starts_with("py:") || name.starts_with("ts:")
            })
            .map(str::to_owned)
            .collect()
    }
}

impl GromaOutput {
    /// The summary comment groma would post.
    pub fn comment(&self) -> String {
        self.json_string("/publish_decision/plan/comment/body")
    }

    /// The labels groma would create, add and remove, as pretty JSON.
    pub fn label_plan(&self) -> String {
        self.json_pretty("/publish_decision/plan/labels")
    }

    /// The files groma analyzed, as pretty JSON.
    pub fn report_files(&self) -> String {
        self.json_pretty("/report/files")
    }

    /// The first line of stdout that starts with `prefix`, or an empty string.
    pub fn line_starting_with(&self, prefix: &str) -> String {
        self.stdout
            .lines()
            .find(|line| line.starts_with(prefix))
            .unwrap_or_default()
            .to_owned()
    }

    /// What follows `prefix` on the first line of stdout that starts with it, or an empty string.
    pub fn text_after(&self, prefix: &str) -> String {
        self.stdout
            .lines()
            .find_map(|line| line.strip_prefix(prefix))
            .unwrap_or_default()
            .to_owned()
    }
}

impl fmt::Display for GromaOutput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            exit_code,
            stdout,
            stderr,
        } = self;
        write!(
            formatter,
            "exit code: {exit_code}\n--- stdout\n{stdout}--- stderr\n{stderr}"
        )
    }
}
