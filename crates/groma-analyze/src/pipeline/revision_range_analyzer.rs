use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult, er_all};
use groma_model::{
    AnalysisReport, AnalyzedContent, Area, Config, DiffContent, FileAnalysis, FileChange, FileDiff,
    PathCategory, ResolvedRevision, RevisionId, RevisionRange, RevisionSide,
};
use groma_vcs::VcsProvider;
use jiff::Timestamp;

use crate::language::{Languages, PackageFile, PackageTarget};
use crate::lines::{ChangedSide, LineClassification};
use crate::path_classification::PathClassifier;

#[derive(Debug)]
pub struct RevisionRangeAnalyzer {
    config: Config,
    path_classifier: PathClassifier,
}

#[derive(Er)]
pub struct CreateRevisionRangeAnalyzerError;

#[derive(Er)]
pub struct AnalyzeRevisionRangeError;

#[derive(Er)]
struct AnalyzeFileError {
    change: FileChange,
}

impl RevisionRangeAnalyzer {
    pub fn new(config: &Config) -> ErResult<Self, CreateRevisionRangeAnalyzerError> {
        Ok(Self {
            path_classifier: PathClassifier::new(&config.paths).er(())?,
            config: config.clone(),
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
        let mut languages = Languages::new(&self.config, &self.path_classifier);
        let mut files = Vec::with_capacity(file_diffs.len());
        for file_diff in file_diffs {
            files.push(
                self.analyze_file(vcs, &mut languages, &range, file_diff)
                    .er(())?,
            );
        }
        Ok(AnalysisReport {
            generated_at,
            range,
            files,
        })
    }

    /// The path's configured category, refined by the package it is in: a source file that the
    /// package builds as an example or bench is one.
    fn classify(
        &self,
        vcs: &impl VcsProvider,
        languages: &mut Languages,
        merge_base: &ResolvedRevision,
        head: &ResolvedRevision,
        change: &FileChange,
    ) -> ErResult<PathCategory, AnalyzeFileError> {
        let path = change.current_path();
        let category = self.path_classifier.category(path);
        if category != PathCategory::Source {
            return Ok(category);
        }
        let revision = if change.head_path().is_some() {
            &head.id
        } else {
            &merge_base.id
        };
        let package_file = languages
            .resolve_owning_package(vcs, revision, path)
            .er(|()| change.clone())?;
        Ok(
            match package_file.map(|PackageFile { area: _, target }| target) {
                Some(PackageTarget::Example) => PathCategory::Example,
                Some(PackageTarget::Bench) => PathCategory::Bench,
                Some(PackageTarget::Other) | None => PathCategory::Source,
            },
        )
    }

    #[tracing::instrument(skip_all, fields(path = %change.current_path()))]
    fn analyze_file(
        &self,
        vcs: &impl VcsProvider,
        languages: &mut Languages,
        RevisionRange {
            base_source: _,
            merge_base,
            head,
        }: &RevisionRange,
        FileDiff { change, content }: FileDiff,
    ) -> ErResult<FileAnalysis, AnalyzeFileError> {
        let path = change.current_path();
        let classified_category = self.classify(vcs, languages, merge_base, head, &change)?;
        let excluded_from_size = self.path_classifier.is_ignored_for_size(path);

        let mut is_test_only = |revision: &ResolvedRevision, path: Option<&Utf8Path>| match path {
            Some(path)
                if classified_category == PathCategory::Source
                    && matches!(content, DiffContent::Text { .. }) =>
            {
                languages
                    .is_test_only(vcs, &revision.id, path)
                    .er(|()| change.clone())
            }
            _ => Ok(false),
        };
        let base_test_only = is_test_only(merge_base, change.base_path())?;
        let head_test_only = is_test_only(head, change.head_path())?;
        let test_only = if change.head_path().is_some() {
            head_test_only
        } else {
            base_test_only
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

                let language = languages.find_language_by_source_path(path);
                let LineClassification {
                    line_counts,
                    parse_notices,
                } = LineClassification::classify_changed_lines(
                    languages,
                    classified_category,
                    [
                        ChangedSide {
                            side: RevisionSide::Base,
                            path: change.base_path(),
                            lines: &deleted_base_lines,
                            source: base_source.as_deref().unwrap_or_default(),
                            test_only: base_test_only,
                        },
                        ChangedSide {
                            side: RevisionSide::Head,
                            path: change.head_path(),
                            lines: &added_head_lines,
                            source: head_source.as_deref().unwrap_or_default(),
                            test_only: head_test_only,
                        },
                    ],
                );

                AnalyzedContent::Text {
                    analyzer: language
                        .map_or("fallback-path", |language| language.analyzer_name())
                        .to_owned(),
                    line_counts,
                    parse_notices,
                }
            }
        };

        let areas = self.resolve_areas(vcs, languages, merge_base, head, &change)?;

        Ok(FileAnalysis {
            change,
            path_category,
            areas,
            excluded_from_size,
            content,
        })
    }

    fn resolve_areas(
        &self,
        vcs: &impl VcsProvider,
        languages: &mut Languages,
        merge_base: &ResolvedRevision,
        head: &ResolvedRevision,
        change: &FileChange,
    ) -> ErResult<Vec<Area>, AnalyzeFileError> {
        let mut areas = Vec::new();
        let head_side = change.head_path().map(|head_path| (&head.id, head_path));
        let base_side = change
            .base_path()
            .filter(|base_path| change.head_path() != Some(*base_path))
            .map(|base_path| (&merge_base.id, base_path));
        for (revision, side_path) in head_side.into_iter().chain(base_side) {
            if !self.path_classifier.can_belong_to_package(side_path) {
                continue;
            }
            if let Some(PackageFile { area, target: _ }) = languages
                .resolve_owning_package(vcs, revision, side_path)
                .er(|()| change.clone())?
                && !areas.contains(&area)
            {
                areas.push(area);
            }
        }
        areas.sort();
        Ok(areas)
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
