use camino::Utf8Path;
use er::{Er, ErContextExt as _, ErIteratorExt as _, ErResult, er_all};
use globset::{Glob, GlobSet};
use groma_model::{GlobPattern, PathCategory, PathPatterns};

#[derive(Clone, Debug)]
pub(crate) struct PathClassifier {
    ignored_for_size: GlobSet,
    categories: [(PathCategory, GlobSet); 6],
}

#[derive(Er)]
pub(crate) struct CompilePathPatternsError;

impl PathClassifier {
    pub(crate) fn new(
        PathPatterns {
            ignore_for_size,
            tests,
            docs,
            ci,
            examples,
            benches,
            tooling,
        }: &PathPatterns,
    ) -> ErResult<Self, CompilePathPatternsError> {
        let error_context = || CompilePathPatternsError;
        let (ignored_for_size, tests, docs, ci, examples, benches, tooling) = er_all!(
            error_context,
            [
                compile("paths.ignore_for_size", ignore_for_size),
                compile("paths.tests", tests),
                compile("paths.docs", docs),
                compile("paths.ci", ci),
                compile("paths.examples", examples),
                compile("paths.benches", benches),
                compile("paths.tooling", tooling),
            ]
        )?;

        Ok(Self {
            ignored_for_size,
            categories: [
                (PathCategory::Test, tests),
                (PathCategory::Documentation, docs),
                (PathCategory::Ci, ci),
                (PathCategory::Example, examples),
                (PathCategory::Bench, benches),
                (PathCategory::Tooling, tooling),
            ],
        })
    }

    #[must_use]
    pub(crate) fn category(&self, path: &Utf8Path) -> PathCategory {
        self.categories
            .iter()
            .find(|(_, glob_set)| glob_set.is_match(path))
            .map_or(PathCategory::Source, |(category, _)| *category)
    }

    /// Whether a path can belong to a package.
    ///
    /// CI and documentation files describe the repository rather than a package, so a change
    /// to one is never reported as a change to the package it happens to sit next to.
    #[must_use]
    pub(crate) fn can_belong_to_package(&self, path: &Utf8Path) -> bool {
        !matches!(
            self.category(path),
            PathCategory::Ci | PathCategory::Documentation
        )
    }

    #[must_use]
    pub(crate) fn is_ignored_for_size(&self, path: &Utf8Path) -> bool {
        self.ignored_for_size.is_match(path)
    }
}

#[derive(Er)]
struct CompileGlobSetError {
    field: &'static str,
}

fn compile(
    field: &'static str,
    glob_patterns: &[GlobPattern],
) -> ErResult<GlobSet, CompileGlobSetError> {
    let globs: Vec<_> = glob_patterns
        .iter()
        .map(|pattern| Glob::new(pattern.as_str()))
        .er_collect_all(field)?;

    GlobSet::new(globs).er(field)
}
