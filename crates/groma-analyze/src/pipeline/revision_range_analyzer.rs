use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult, er_all};
use groma_model::{
    AnalysisReport, AnalyzedContent, AttributePath, Config, DiffContent, FileAnalysis, FileChange,
    FileDiff, PathCategory, ResolvedRevision, RevisionId, RevisionRange, WorkspaceConfig,
};
use groma_vcs::VcsProvider;
use jiff::Timestamp;

use super::module_gate_resolver::ModuleGateResolver;
use crate::{
    AnalyzerRegistry, CargoCrateAreas, CrateFile, CrateTarget, LineClassification,
    LineClassificationInput, ModuleGates, PathClassifier, RustTreeSitterAnalyzer, SourceLines,
};

#[derive(Debug)]
pub struct RevisionRangeAnalyzer {
    discover_cargo_crate_areas: bool,
    path_classifier: PathClassifier,
    analyzer_registry: AnalyzerRegistry,
    test_attributes: Vec<AttributePath>,
}

#[derive(Er)]
pub struct CreateRevisionRangeAnalyzerError;

#[derive(Er)]
pub struct AnalyzeRevisionRangeError;

#[derive(Er)]
pub struct AnalyzeFileError {
    pub change: FileChange,
}

impl RevisionRangeAnalyzer {
    pub fn new(
        Config {
            schema_version: _,
            workspace:
                WorkspaceConfig {
                    auto_discover_cargo,
                    crate_label_prefix: _,
                    crate_label_color: _,
                },
            paths,
            rust,
            rules: _,
            publish: _,
        }: &Config,
    ) -> ErResult<Self, CreateRevisionRangeAnalyzerError> {
        Ok(Self {
            discover_cargo_crate_areas: *auto_discover_cargo,
            path_classifier: PathClassifier::new(paths).er(())?,
            analyzer_registry: AnalyzerRegistry::default()
                .with_analyzer(RustTreeSitterAnalyzer::new(rust)),
            test_attributes: rust.test_attributes.clone(),
        })
    }

    #[tracing::instrument(skip(self, vcs))]
    pub fn analyze(
        &self,
        vcs: &impl VcsProvider,
        range: RevisionRange,
        generated_at: Timestamp,
    ) -> ErResult<AnalysisReport, AnalyzeRevisionRangeError> {
        let file_diffs = vcs
            .diff_files(&range.merge_base.id, &range.head.id)
            .er(())?;
        let mut cargo_crate_areas = CargoCrateAreas::default();
        let mut module_gates = ModuleGateResolver::new(self.test_attributes.clone());
        let mut files = Vec::with_capacity(file_diffs.len());
        for file_diff in file_diffs {
            files.push(
                self.analyze_file(
                    vcs,
                    &mut cargo_crate_areas,
                    &mut module_gates,
                    &range,
                    file_diff,
                )
                .er(())?,
            );
        }
        Ok(AnalysisReport {
            generated_at,
            range,
            files,
        })
    }

    /// The path's configured category, refined by Cargo: a source file that Cargo builds as an
    /// example or bench is one.
    fn classify(
        &self,
        vcs: &impl VcsProvider,
        cargo_crate_areas: &mut CargoCrateAreas,
        merge_base: &ResolvedRevision,
        head: &ResolvedRevision,
        change: &FileChange,
    ) -> ErResult<PathCategory, AnalyzeFileError> {
        let path = change.current_path();
        let category = self.path_classifier.category(path);
        if category != PathCategory::Source || !self.discover_cargo_crate_areas {
            return Ok(category);
        }
        let revision = if change.head_path().is_some() {
            &head.id
        } else {
            &merge_base.id
        };
        let crate_file = cargo_crate_areas
            .crate_file(vcs, revision, path)
            .er(|()| change.clone())?;
        Ok(
            match crate_file.map(|CrateFile { area: _, target }| target) {
                Some(CrateTarget::Example) => PathCategory::Example,
                Some(CrateTarget::Bench) => PathCategory::Bench,
                Some(CrateTarget::Other) | None => PathCategory::Source,
            },
        )
    }

    #[tracing::instrument(skip_all, fields(path = %change.current_path()))]
    fn analyze_file(
        &self,
        vcs: &impl VcsProvider,
        cargo_crate_areas: &mut CargoCrateAreas,
        module_gates: &mut ModuleGateResolver,
        RevisionRange {
            base_source: _,
            merge_base,
            head,
        }: &RevisionRange,
        FileDiff { change, content }: FileDiff,
    ) -> ErResult<FileAnalysis, AnalyzeFileError> {
        let path = change.current_path();
        let classified_category =
            self.classify(vcs, cargo_crate_areas, merge_base, head, &change)?;
        let excluded_from_size = self.path_classifier.is_ignored_for_size(path);

        let gates = if matches!(content, DiffContent::Text { .. })
            && classified_category == PathCategory::Source
        {
            ModuleGates {
                base_test_only: module_gates
                    .test_only(vcs, &merge_base.id, change.base_path())
                    .er(|()| change.clone())?,
                head_test_only: module_gates
                    .test_only(vcs, &head.id, change.head_path())
                    .er(|()| change.clone())?,
            }
        } else {
            ModuleGates::default()
        };
        let test_only = if change.head_path().is_some() {
            gates.head_test_only
        } else {
            gates.base_test_only
        };
        let path_category = if test_only {
            PathCategory::Test
        } else {
            classified_category
        };

        let content = match content {
            DiffContent::Binary => AnalyzedContent::Binary,
            DiffContent::Text {
                deleted_base_lines,
                added_head_lines,
            } => {
                let base_read = change
                    .base_path()
                    .map(|path| read_changed_source(vcs, &merge_base.id, path));
                let head_read = change
                    .head_path()
                    .map(|path| read_changed_source(vcs, &head.id, path));
                let error_context = |()| change.clone();
                let (base_source, head_source) = er_all!(
                    error_context,
                    [base_read.transpose(), head_read.transpose()]
                )?;

                let analyzer = self.analyzer_registry.analyzer_for(path);
                let input = LineClassificationInput {
                    path_category: classified_category,
                    module_gates: gates,
                    deleted_base_lines: &deleted_base_lines,
                    added_head_lines: &added_head_lines,
                    base_source: SourceLines::new(base_source.as_deref().unwrap_or_default()),
                    head_source: SourceLines::new(head_source.as_deref().unwrap_or_default()),
                };
                let LineClassification {
                    line_counts,
                    parse_notices,
                } = analyzer.classify_lines(input);

                AnalyzedContent::Text {
                    analyzer: analyzer.name().to_owned(),
                    line_counts,
                    parse_notices,
                }
            }
        };

        let mut areas = Vec::new();
        if self.discover_cargo_crate_areas {
            let head_side = change.head_path().map(|head_path| (&head.id, head_path));
            let base_side = change
                .base_path()
                .filter(|base_path| change.head_path() != Some(*base_path))
                .map(|base_path| (&merge_base.id, base_path));
            for (revision, side_path) in head_side.into_iter().chain(base_side) {
                if !self.path_classifier.claims_crate_area(side_path) {
                    continue;
                }
                if let Some(CrateFile { area, target: _ }) = cargo_crate_areas
                    .crate_file(vcs, revision, side_path)
                    .er(|()| change.clone())?
                    && !areas.contains(&area)
                {
                    areas.push(area);
                }
            }
            areas.sort();
        }

        Ok(FileAnalysis {
            change,
            path_category,
            areas,
            excluded_from_size,
            content,
        })
    }
}

#[derive(Er)]
enum ReadChangedSourceError {
    Read,
    Missing {
        revision: RevisionId,
        path: Utf8PathBuf,
    },
}

fn read_changed_source(
    vcs: &impl VcsProvider,
    revision: &RevisionId,
    path: &Utf8Path,
) -> ErResult<Vec<u8>, ReadChangedSourceError> {
    vcs.read_file_at(revision, path)
        .er(ReadChangedSourceError::read)?
        .er(|| ReadChangedSourceError::missing(revision.clone(), path))
}
