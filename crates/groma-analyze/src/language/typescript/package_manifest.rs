use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult};
use groma_model::{PackageLanguage, RevisionId};
use groma_vcs::VcsProvider;
use serde::Deserialize;

use crate::language::manifest_packages::{
    DirectoryPackage, ManifestFormat, ReadManifestError, WorkspaceMembers,
};

pub(super) const PACKAGE_JSON: &str = "package.json";
const PNPM_WORKSPACE: &str = "pnpm-workspace.yaml";

/// Reads TypeScript and JavaScript packages from `package.json`, with workspace membership from
/// `pnpm-workspace.yaml` or `package.json`'s `workspaces` field.
#[derive(Debug, Default)]
pub(super) struct TypeScriptManifestFormat;

#[derive(Er)]
struct ReadPackageManifestFileError {
    path: Utf8PathBuf,
}

#[derive(Deserialize)]
struct PackageJson {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    workspaces: Option<WorkspacesField>,
}

/// npm, yarn and bun write `workspaces` as either an array of globs or `{ "packages": [...] }`.
#[derive(Deserialize)]
#[serde(untagged)]
enum WorkspacesField {
    List(Vec<String>),
    Object {
        #[serde(default)]
        packages: Vec<String>,
    },
    /// Ignore malformed shapes so a package's own `name` is not lost.
    Other(serde::de::IgnoredAny),
}

impl WorkspacesField {
    fn into_patterns(self) -> Option<Vec<String>> {
        match self {
            Self::List(patterns) | Self::Object { packages: patterns } => Some(patterns),
            Self::Other(_) => None,
        }
    }
}

impl ManifestFormat for TypeScriptManifestFormat {
    fn language(&self) -> PackageLanguage {
        PackageLanguage::TypeScript
    }

    fn manifest_file_name(&self) -> &'static str {
        PACKAGE_JSON
    }

    fn test_directory_names(&self) -> &'static [&'static str] {
        &["__tests__", "e2e", "test", "tests"]
    }

    fn read_directory(
        &self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        directory: &Utf8Path,
    ) -> ErResult<Option<DirectoryPackage>, ReadManifestError> {
        let package_json_path = directory.join(PACKAGE_JSON);
        let package_json = vcs
            .read_file_at(revision, &package_json_path)
            .er(())?
            .and_then(|content| {
                parse_package_json(&package_json_path, &content)
                    .inspect_err(|error| {
                        tracing::warn!(
                            revision = revision.as_str(),
                            report = %error.er_report(),
                            "ignoring unreadable package.json"
                        );
                    })
                    .ok()
            });

        let pnpm_workspace_path = directory.join(PNPM_WORKSPACE);
        let pnpm_workspace = vcs
            .read_file_at(revision, &pnpm_workspace_path)
            .er(())?
            .and_then(|content| {
                parse_pnpm_workspace(&pnpm_workspace_path, &content)
                    .inspect_err(|error| {
                        tracing::warn!(
                            revision = revision.as_str(),
                            report = %error.er_report(),
                            "ignoring unreadable pnpm-workspace.yaml"
                        );
                    })
                    .ok()
                    .flatten()
            });

        match (package_json, pnpm_workspace) {
            (None, None) => Ok(None),
            (package_json, pnpm_workspace) => {
                let (name, package_workspace) = match package_json {
                    Some((name, workspace)) => (name, workspace),
                    None => (None, None),
                };
                Ok(Some(DirectoryPackage {
                    name,
                    workspace: pnpm_workspace.or(package_workspace),
                }))
            }
        }
    }
}

fn parse_package_json(
    path: &Utf8Path,
    content: &[u8],
) -> ErResult<(Option<String>, Option<WorkspaceMembers>), ReadPackageManifestFileError> {
    let PackageJson { name, workspaces } = serde_json::from_slice(content).er(path)?;
    let name = name
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty());
    let workspace = workspaces
        .and_then(WorkspacesField::into_patterns)
        .map(|patterns| WorkspaceMembers::from_patterns(&patterns))
        .transpose()
        .er(path)?;
    Ok((name, workspace))
}

fn parse_pnpm_workspace(
    path: &Utf8Path,
    content: &[u8],
) -> ErResult<Option<WorkspaceMembers>, ReadPackageManifestFileError> {
    let text = std::str::from_utf8(content).er(path)?;
    let Some(patterns) = parse_pnpm_workspace_packages(text) else {
        return Ok(None);
    };
    let members = WorkspaceMembers::from_patterns(&patterns).er(path)?;
    Ok(Some(members))
}

/// Extracts the top-level `packages` sequence from a `pnpm-workspace.yaml`, returning `None` when
/// the file only holds pnpm settings such as `minimumReleaseAge`.
fn parse_pnpm_workspace_packages(text: &str) -> Option<Vec<String>> {
    let mut lines = text.lines().enumerate().peekable();
    while let Some((index, raw_line)) = lines.next() {
        let line = if index == 0 {
            raw_line.strip_prefix('\u{feff}').unwrap_or(raw_line)
        } else {
            raw_line
        };
        if line.starts_with([' ', '\t']) {
            continue;
        }
        let Some(after_key) = line.strip_prefix("packages") else {
            continue;
        };
        let after_key = after_key.trim_start_matches([' ', '\t']);
        let Some(after_colon) = after_key.strip_prefix(':') else {
            continue;
        };
        let inline_value = strip_yaml_comment(after_colon).trim();
        if inline_value.starts_with('[') {
            let mut flow = inline_value.to_owned();
            while !has_closing_bracket(&flow) {
                let Some((_, next_line)) = lines.next() else {
                    break;
                };
                flow.push(' ');
                flow.push_str(strip_yaml_comment(next_line).trim());
            }
            return Some(parse_flow_sequence(&flow));
        }
        if !inline_value.is_empty() {
            return None;
        }

        let mut patterns = Vec::new();
        while let Some((_, next_line)) = lines.peek().copied() {
            let trimmed = next_line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                lines.next();
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix('-')
                && (rest.is_empty() || rest.starts_with([' ', '\t']))
            {
                lines.next();
                if let Some(item) = parse_yaml_scalar(rest) {
                    patterns.push(item);
                }
            } else {
                break;
            }
        }
        return Some(patterns);
    }
    None
}

fn has_closing_bracket(flow: &str) -> bool {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for character in flow.chars() {
        match quote {
            Some('"') if escaped => escaped = false,
            Some('"') if character == '\\' => escaped = true,
            Some(delimiter) if character == delimiter => quote = None,
            None if character == '\'' || character == '"' => quote = Some(character),
            None if character == ']' => return true,
            Some(_) | None => {}
        }
    }
    false
}

fn parse_flow_sequence(flow: &str) -> Vec<String> {
    let Some(inner) = flow.trim().strip_prefix('[') else {
        return Vec::new();
    };
    let mut items = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for character in inner.chars() {
        match quote {
            Some('"') if escaped => {
                current.push(character);
                escaped = false;
            }
            Some('"') if character == '\\' => {
                current.push(character);
                escaped = true;
            }
            Some(delimiter) if character == delimiter => {
                current.push(character);
                quote = None;
            }
            None if character == '\'' || character == '"' => {
                current.push(character);
                quote = Some(character);
            }
            None if character == ',' => {
                if let Some(item) = parse_yaml_scalar(&current) {
                    items.push(item);
                }
                current.clear();
            }
            None if character == ']' => break,
            Some(_) | None => current.push(character),
        }
    }
    if let Some(item) = parse_yaml_scalar(&current) {
        items.push(item);
    }
    items
}

fn parse_yaml_scalar(raw: &str) -> Option<String> {
    let trimmed = strip_yaml_comment(raw).trim();
    if trimmed.is_empty() {
        return None;
    }
    let value = if let Some(inner) = trimmed
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
    {
        inner.replace("''", "'")
    } else if let Some(inner) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        unescape_double_quoted(inner)
    } else {
        trimmed.to_owned()
    };
    (!value.is_empty()).then_some(value)
}

fn unescape_double_quoted(inner: &str) -> String {
    let mut result = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(character) = chars.next() {
        if character == '\\'
            && let Some(escaped) = chars.next()
        {
            result.push(escaped);
            continue;
        }
        result.push(character);
    }
    result
}

/// Strips a `#` comment outside single- or double-quoted scalars.
fn strip_yaml_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut previous_was_whitespace = true;
    for (index, character) in line.char_indices() {
        match quote {
            Some('"') if escaped => escaped = false,
            Some('"') if character == '\\' => escaped = true,
            Some(delimiter) if character == delimiter => quote = None,
            None if character == '\'' || character == '"' => quote = Some(character),
            None if character == '#' && previous_was_whitespace => {
                return line.get(..index).unwrap_or(line);
            }
            Some(_) | None => {}
        }
        previous_was_whitespace = character.is_whitespace();
    }
    line
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::parse_pnpm_workspace_packages;

    #[test]
    fn pnpm_workspace_without_packages_key_is_not_a_workspace() {
        let yaml = indoc! {r"
            minimumReleaseAge: 1440
        "};

        assert_eq!(parse_pnpm_workspace_packages(yaml), None);
    }

    #[test]
    fn pnpm_workspace_ignores_nested_packages_key() {
        let yaml = indoc! {r"
            settings:
              packages:
                - 'packages/*'
        "};

        assert_eq!(parse_pnpm_workspace_packages(yaml), None);
    }

    #[test]
    fn pnpm_workspace_parses_block_sequence_with_quotes_exclusions_and_comments() {
        let yaml = indoc! {r#"
            minimumReleaseAge: 1440
            packages: # workspace globs
              - 'packages/*'
              - "apps/*"
              - libs/* # inline comment
              - '!packages/fixtures'
              - 'packages/c#'
            onlyBuiltDependencies:
              - esbuild
        "#};

        assert_eq!(
            parse_pnpm_workspace_packages(yaml),
            Some(vec![
                "packages/*".to_owned(),
                "apps/*".to_owned(),
                "libs/*".to_owned(),
                "!packages/fixtures".to_owned(),
                "packages/c#".to_owned(),
            ])
        );
    }

    #[test]
    fn pnpm_workspace_parses_single_and_multiline_flow_sequences() {
        let single_line = "packages: ['packages/*', \"!packages/fixtures\"] # members";
        assert_eq!(
            parse_pnpm_workspace_packages(single_line),
            Some(vec![
                "packages/*".to_owned(),
                "!packages/fixtures".to_owned(),
            ])
        );

        let multi_line = indoc! {r#"
            packages: [
              'packages/*',
              "apps/*", # trailing comma
            ]
        "#};
        assert_eq!(
            parse_pnpm_workspace_packages(multi_line),
            Some(vec!["packages/*".to_owned(), "apps/*".to_owned()])
        );
    }
}
