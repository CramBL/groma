use caliper_model::{
    AnalysisReport, AnalyzedContent, Config, DiffContent, FileAnalysis, FileChange, FileDiff,
    RevisionRange,
};
use caliper_vcs::VcsProvider;
use er::{Er, ErContextExt as _, ErResult};
use jiff::Timestamp;

use crate::{
    AnalyzerRegistry, LineClassification, LineClassificationInput, PathClassifier,
    RustTreeSitterAnalyzer, SourceLines,
};

#[derive(Debug)]
pub struct RevisionRangeAnalyzer {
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
            workspace: _,
            paths,
            rust,
            rules: _,
            publish: _,
        }: &Config,
    ) -> ErResult<Self, CreateRevisionRangeAnalyzerError> {
        Ok(Self {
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
        let mut files = Vec::with_capacity(file_diffs.len());
        for file_diff in file_diffs {
            files.push(self.analyze_file(vcs, &range, file_diff).er(())?);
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
        RevisionRange { merge_base, head }: &RevisionRange,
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

        Ok(FileAnalysis {
            change,
            path_category,
            areas: Vec::new(),
            excluded_from_size,
            content,
        })
    }
}
