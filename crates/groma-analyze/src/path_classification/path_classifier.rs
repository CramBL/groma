use camino::Utf8Path;
use er::{Er, ErContextExt as _, ErResult};
use globset::{Glob, GlobSet, GlobSetBuilder};
use groma_model::{GlobPattern, PathCategory, PathPatterns};

#[derive(Debug)]
pub struct PathClassifier {
    ignored_for_size: GlobSet,
    categories: [(PathCategory, GlobSet); 6],
}

#[derive(Er)]
pub struct CompilePathPatternsError {
    pub field: &'static str,
}

impl PathClassifier {
    pub fn new(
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
        Ok(Self {
            ignored_for_size: compile(ignore_for_size).er("paths.ignore_for_size")?,
            categories: [
                (PathCategory::Test, compile(tests).er("paths.tests")?),
                (PathCategory::Documentation, compile(docs).er("paths.docs")?),
                (PathCategory::Ci, compile(ci).er("paths.ci")?),
                (
                    PathCategory::Example,
                    compile(examples).er("paths.examples")?,
                ),
                (PathCategory::Bench, compile(benches).er("paths.benches")?),
                (PathCategory::Tooling, compile(tooling).er("paths.tooling")?),
            ],
        })
    }

    #[must_use]
    pub fn category(&self, path: &Utf8Path) -> PathCategory {
        self.categories
            .iter()
            .find(|(_, glob_set)| glob_set.is_match(path))
            .map_or(PathCategory::Source, |(category, _)| *category)
    }

    /// Whether a path can belong to a Cargo package.
    ///
    /// CI and documentation files describe the repository rather than a crate, so a change to
    /// one is never reported as a change to the crate it happens to sit next to.
    #[must_use]
    pub fn claims_crate_area(&self, path: &Utf8Path) -> bool {
        !matches!(
            self.category(path),
            PathCategory::Ci | PathCategory::Documentation
        )
    }

    #[must_use]
    pub fn is_ignored_for_size(&self, path: &Utf8Path) -> bool {
        self.ignored_for_size.is_match(path)
    }
}

#[derive(Er)]
struct CompileGlobSetError;

fn compile(glob_patterns: &[GlobPattern]) -> ErResult<GlobSet, CompileGlobSetError> {
    let mut builder = GlobSetBuilder::new();
    for glob_pattern in glob_patterns {
        let glob = Glob::new(glob_pattern.as_str()).er(())?;
        builder.add(glob);
    }
    builder.build().er(())
}
