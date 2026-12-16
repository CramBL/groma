use std::collections::BTreeSet;

use er::{Er, ErContextExt as _, ErResult};
use groma_model::{Area, FileAnalysis, LabelDefinition, WorkspaceConfig};

use crate::crate_labels::crate_label_definition;

#[derive(Er)]
pub(super) struct AreaLabelError {
    pub(super) area: Area,
}

pub(super) fn area_labels(
    WorkspaceConfig {
        auto_discover_cargo,
        crate_label_prefix,
        crate_label_color,
    }: &WorkspaceConfig,
    files: &[FileAnalysis],
) -> ErResult<Vec<LabelDefinition>, AreaLabelError> {
    if !*auto_discover_cargo {
        return Ok(Vec::new());
    }

    let areas: BTreeSet<&Area> = files.iter().flat_map(|file| &file.areas).collect();
    areas
        .into_iter()
        .map(|area| match area {
            Area::Crate { crate_name } => {
                crate_label_definition(crate_label_prefix, crate_label_color.as_ref(), crate_name)
                    .er(|()| area.clone())
            }
        })
        .collect()
}
