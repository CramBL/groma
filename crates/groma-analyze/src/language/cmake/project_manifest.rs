use camino::Utf8Path;
use er::{ErContextExt as _, ErResult};
use groma_model::{PackageLanguage, RevisionId};
use groma_vcs::VcsProvider;
use tree_sitter::Node;

use crate::language::manifest_packages::{DirectoryPackage, ManifestFormat, ReadManifestError};
use crate::language::parser::parse_source;

const TEST_DIRECTORIES: &[&str] = &["tests", "test", "integration-tests", "fixtures", "testdata"];

const PROJECT_KEYWORDS: &[&str] = &[
    "VERSION",
    "COMPAT_VERSION",
    "DESCRIPTION",
    "HOMEPAGE_URL",
    "SPDX_LICENSE",
    "LANGUAGES",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CMakeProjectLanguage {
    C,
    Cpp,
    Both,
}

#[derive(Debug, PartialEq, Eq)]
struct CMakeProject {
    name: String,
    language: CMakeProjectLanguage,
}

#[derive(Debug)]
pub(crate) struct CMakeManifestFormat {
    language: PackageLanguage,
}

impl CMakeManifestFormat {
    pub(crate) const fn new(language: PackageLanguage) -> Self {
        Self { language }
    }

    fn matches(&self, project_language: CMakeProjectLanguage) -> bool {
        matches!(
            (self.language, project_language),
            (
                PackageLanguage::C,
                CMakeProjectLanguage::C | CMakeProjectLanguage::Both,
            ) | (
                PackageLanguage::Cpp,
                CMakeProjectLanguage::Cpp | CMakeProjectLanguage::Both,
            )
        )
    }
}

impl ManifestFormat for CMakeManifestFormat {
    fn language(&self) -> PackageLanguage {
        self.language
    }

    fn manifest_file_name(&self) -> &'static str {
        "CMakeLists.txt"
    }

    fn test_directory_names(&self) -> &'static [&'static str] {
        TEST_DIRECTORIES
    }

    fn read_directory(
        &self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        directory: &Utf8Path,
    ) -> ErResult<Option<DirectoryPackage>, ReadManifestError> {
        if directory
            .components()
            .any(|component| component.as_str() == "integration-tests")
        {
            return Ok(None);
        }
        let manifest_path = directory.join("CMakeLists.txt");
        let Some(contents) = vcs.read_file_at(revision, &manifest_path).er(())? else {
            return Ok(None);
        };
        let Some(project) = parse_cmake_project(&contents) else {
            return Ok(None);
        };
        if !self.matches(project.language) {
            return Ok(None);
        }
        Ok(Some(DirectoryPackage {
            name: Some(project.name),
            workspace: None,
        }))
    }
}

fn parse_cmake_project(source: &[u8]) -> Option<CMakeProject> {
    let tree = parse_source(&tree_sitter_cmake::LANGUAGE.into(), source).ok()?;
    find_project_command(tree.root_node(), source)
}

fn find_project_command(node: Node<'_>, source: &[u8]) -> Option<CMakeProject> {
    if node.kind() == "normal_command"
        && let Some(project) = parse_normal_command(node, source)
    {
        return Some(project);
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if let Some(project) = find_project_command(child, source) {
            return Some(project);
        }
    }
    None
}

fn parse_normal_command(node: Node<'_>, source: &[u8]) -> Option<CMakeProject> {
    let mut cursor = node.walk();
    let mut command_name: Option<&str> = None;
    let mut arguments: Vec<&str> = Vec::new();
    for child in node.children(&mut cursor) {
        match child.kind() {
            "identifier" if command_name.is_none() => {
                command_name = child.utf8_text(source).ok();
            }
            "argument_list" => {
                let mut arg_cursor = child.walk();
                for arg in child.children(&mut arg_cursor) {
                    if arg.kind() == "argument"
                        && let Ok(text) = arg.utf8_text(source)
                    {
                        arguments.push(strip_quotes(text));
                    }
                }
            }
            _ => {}
        }
    }
    if !command_name.is_some_and(|name| name.eq_ignore_ascii_case("project")) {
        return None;
    }
    let name = arguments.first().copied()?.trim();
    if name.is_empty() || name.contains("${") {
        return None;
    }
    let language = parse_project_languages(arguments.get(1..).unwrap_or_default())?;
    Some(CMakeProject {
        name: name.to_owned(),
        language,
    })
}

fn parse_project_languages(arguments: &[&str]) -> Option<CMakeProjectLanguage> {
    let Some(languages_index) = arguments
        .iter()
        .position(|arg| arg.eq_ignore_ascii_case("LANGUAGES"))
    else {
        return Some(CMakeProjectLanguage::Both);
    };

    let mut has_c = false;
    let mut has_cxx = false;
    for arg in arguments.get(languages_index + 1..).unwrap_or_default() {
        if PROJECT_KEYWORDS
            .iter()
            .any(|keyword| arg.eq_ignore_ascii_case(keyword))
        {
            break;
        }
        if arg.eq_ignore_ascii_case("C") {
            has_c = true;
        } else if arg.eq_ignore_ascii_case("CXX") {
            has_cxx = true;
        }
    }
    match (has_c, has_cxx) {
        (true, false) => Some(CMakeProjectLanguage::C),
        (false, true) => Some(CMakeProjectLanguage::Cpp),
        (true, true) => Some(CMakeProjectLanguage::Both),
        (false, false) => None,
    }
}

fn strip_quotes(text: &str) -> &str {
    text.strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_c_only_project() {
        let project = parse_cmake_project(b"project(GeoTraceC VERSION 0.7.0 LANGUAGES C)\n");
        assert_eq!(
            project,
            Some(CMakeProject {
                name: "GeoTraceC".to_owned(),
                language: CMakeProjectLanguage::C,
            })
        );
    }

    #[test]
    fn parses_cpp_only_project() {
        let project = parse_cmake_project(b"project(GeoTraceCpp VERSION 0.7.0 LANGUAGES CXX)\n");
        assert_eq!(
            project,
            Some(CMakeProject {
                name: "GeoTraceCpp".to_owned(),
                language: CMakeProjectLanguage::Cpp,
            })
        );
    }

    #[test]
    fn defaults_omitted_languages_to_both() {
        let project = parse_cmake_project(b"project(\"MixedLib\" VERSION 1.0)\n");
        assert_eq!(
            project,
            Some(CMakeProject {
                name: "MixedLib".to_owned(),
                language: CMakeProjectLanguage::Both,
            })
        );
    }

    #[test]
    fn ignores_languages_none() {
        let project = parse_cmake_project(b"project(DocsOnly LANGUAGES NONE)\n");
        assert_eq!(project, None);
    }
}
