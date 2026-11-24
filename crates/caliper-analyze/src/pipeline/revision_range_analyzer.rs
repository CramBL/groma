use caliper_model::{
    AnalysisReport, AnalyzedContent, Config, DiffContent, FileAnalysis, FileChange, FileDiff,
    RevisionRange, WorkspaceConfig,
};
use caliper_vcs::VcsProvider;
use er::{Er, ErContextExt as _, ErResult};
use jiff::Timestamp;

use crate::{
    AnalyzerRegistry, CargoCrateAreas, LineClassification, LineClassificationInput, PathClassifier,
    RustTreeSitterAnalyzer, SourceLines,
};

#[derive(Debug)]
pub struct RevisionRangeAnalyzer {
    discover_cargo_crate_areas: bool,
    path_classifier: PathClassifier,
    analyzer_registry: AnalyzerRegistry,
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
        let mut files = Vec::with_capacity(file_diffs.len());
        for file_diff in file_diffs {
            files.push(
                self.analyze_file(vcs, &mut cargo_crate_areas, &range, file_diff)
                    .er(())?,
            );
        }
        Ok(AnalysisReport {
            generated_at,
            range,
            files,
        })
    }

    #[tracing::instrument(skip_all, fields(path = %change.current_path()))]
    fn analyze_file(
        &self,
        vcs: &impl VcsProvider,
        cargo_crate_areas: &mut CargoCrateAreas,
        RevisionRange {
            base_source: _,
            merge_base,
            head,
        }: &RevisionRange,
        FileDiff { change, content }: FileDiff,
    ) -> ErResult<FileAnalysis, AnalyzeFileError> {
        let path = change.current_path();
        let path_category = self.path_classifier.category(path);
        let excluded_from_size = self.path_classifier.is_ignored_for_size(path);

        let content = match content {
            DiffContent::Binary => AnalyzedContent::Binary,
            DiffContent::Text {
                deleted_base_lines,
                added_head_lines,
            } => {
                let base_source = match change.base_path() {
                    Some(base_path) => vcs
                        .read_file_at(&merge_base.id, base_path)
                        .er(|()| change.clone())?,
                    None => None,
                };
                let head_source = match change.head_path() {
                    Some(head_path) => vcs
                        .read_file_at(&head.id, head_path)
                        .er(|()| change.clone())?,
                    None => None,
                };
                let analyzer = self.analyzer_registry.analyzer_for(path);
                let LineClassification {
                    line_counts,
                    parse_notices,
                } = analyzer.classify_lines(LineClassificationInput {
                    path_category,
                    deleted_base_lines: &deleted_base_lines,
                    added_head_lines: &added_head_lines,
                    base_source: SourceLines::new(base_source.as_deref().unwrap_or_default()),
                    head_source: SourceLines::new(head_source.as_deref().unwrap_or_default()),
                });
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
                if let Some(area) = cargo_crate_areas
                    .area_of(vcs, revision, side_path)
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
