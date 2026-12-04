use caliper_analyze::RevisionRangeAnalyzer;
use caliper_model::{AnalysisReport, BaseRefSource, Config, ResolvedRevision, RevisionRange};
use caliper_vcs::{BaseRef, GitVcs, StackPlacement, VcsProvider, resolve_base_ref};
use er::{Er, ErContextExt as _, ErResult};
use jiff::Timestamp;

pub(crate) enum BaseSelection {
    Resolve { explicit_base: Option<String> },
    PullRequest { base_reference: String },
}

pub(crate) struct AnalyzedRevisions {
    pub(crate) report: AnalysisReport,
    pub(crate) stack_placement: Option<StackPlacement>,
}

#[derive(Er)]
pub(crate) struct AnalyzeRevisionsError {
    pub(crate) head: String,
}

pub(crate) fn analyze_revisions(
    vcs: &GitVcs,
    config: &Config,
    base_selection: BaseSelection,
    head: &str,
) -> ErResult<AnalyzedRevisions, AnalyzeRevisionsError> {
    let BaseRef {
        reference: base,
        source: base_source,
        stack_placement,
    } = match base_selection {
        BaseSelection::Resolve { explicit_base } => {
            resolve_base_ref(vcs, explicit_base, head).er(head)?
        }
        BaseSelection::PullRequest { base_reference } => BaseRef {
            reference: base_reference,
            source: BaseRefSource::PullRequest,
            stack_placement: None,
        },
    };
    let range = RevisionRange {
        base_source,
        merge_base: ResolvedRevision {
            id: vcs.resolve_merge_base(&base, head).er(head)?,
            reference: base,
        },
        head: ResolvedRevision {
            id: vcs.resolve_revision(head).er(head)?,
            reference: head.to_owned(),
        },
    };
    let report = RevisionRangeAnalyzer::new(config)
        .er(head)?
        .analyze(vcs, range, Timestamp::now())
        .er(head)?;
    Ok(AnalyzedRevisions {
        report,
        stack_placement,
    })
}
