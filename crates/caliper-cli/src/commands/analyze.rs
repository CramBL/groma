use std::fs;

use caliper_model::{
    AnalysisArtifact, AnalysisReport, ArtifactSchemaVersion, ResolvedRevision, ReviewNumber,
    RevisionRange,
};
use caliper_vcs::GitVcs;
use camino::Utf8PathBuf;
use er::{Er, ErContextExt as _, ErResult};

use crate::arguments::{AnalyzeArguments, ConfigSourceArguments};
use crate::config_file::{read_config, resolve_config_path};
use crate::revision_analysis::{AnalyzedRevisions, analyze_revisions};
use crate::working_directory::current_directory;

#[derive(Er)]
pub(crate) struct AnalyzeError;

pub(crate) fn analyze(
    AnalyzeArguments {
        config_source: ConfigSourceArguments { config_path },
        base,
        head,
        review_number,
        output,
    }: AnalyzeArguments,
) -> ErResult<(), AnalyzeError> {
    let working_directory = current_directory().er(())?;
    let config_path = resolve_config_path(config_path, &working_directory).er(())?;
    let config = read_config(&config_path).er(())?;
    let vcs = GitVcs::discover(&working_directory).er(())?;
    let AnalyzedRevisions {
        report,
        stack_placement: _,
    } = analyze_revisions(&vcs, &config, base, &head).er(())?;

    let summary = summary_line(&report, &output);
    write_artifact(
        &AnalysisArtifact {
            schema_version: ArtifactSchemaVersion::V1,
            review_number: review_number.map(ReviewNumber),
            report,
        },
        &output,
    )
    .er(())?;
    println!("{summary}");
    Ok(())
}

#[derive(Er)]
pub(crate) struct WriteArtifactError {
    pub(crate) path: Utf8PathBuf,
}

fn write_artifact(
    artifact: &AnalysisArtifact,
    path: &Utf8PathBuf,
) -> ErResult<(), WriteArtifactError> {
    let json = serde_json::to_string_pretty(artifact).er(path)?;
    if let Some(parent) = path.parent().filter(|parent| !parent.as_str().is_empty()) {
        fs::create_dir_all(parent).er(path)?;
    }
    fs::write(path, json + "\n").er(path)
}

fn summary_line(
    AnalysisReport {
        generated_at: _,
        range:
            RevisionRange {
                base_source: _,
                merge_base,
                head,
            },
        files,
    }: &AnalysisReport,
    output: &Utf8PathBuf,
) -> String {
    let ResolvedRevision {
        reference: base_reference,
        id: _,
    } = merge_base;
    let ResolvedRevision {
        reference: head_reference,
        id: _,
    } = head;
    let file_count = files.len();
    let noun = if file_count == 1 { "file" } else { "files" };
    format!(
        "Analyzed {file_count} changed {noun} in {base_reference}..{head_reference} and wrote {output}"
    )
}
