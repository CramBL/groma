use std::collections::BTreeSet;

use caliper_model::{Area, FileAnalysis, LabelDefinition, LabelName, WorkspaceConfig};
use er::{Er, ErContextExt as _, ErResult};

#[derive(Er)]
pub(super) struct AreaLabelError {
    pub(super) area: Area,
}

pub(super) fn area_labels(
    WorkspaceConfig {
        auto_discover_cargo: _,
        crate_label_prefix,
        crate_label_color,
    }: &WorkspaceConfig,
    files: &[FileAnalysis],
) -> ErResult<Vec<LabelDefinition>, AreaLabelError> {
    let areas: BTreeSet<&Area> = files.iter().flat_map(|file| &file.areas).collect();
    areas
        .into_iter()
        .map(|area| match area {
            Area::Crate { crate_name } => {
                let name =
                    LabelName::try_from(format!("{}{crate_name}", crate_label_prefix.as_str()))
                        .er(|()| area.clone())?;
                Ok(LabelDefinition {
                    name,
                    color: crate_label_color.clone(),
                    description: Some(format!("Touches {crate_name}")),
                })
            }
        })
        .collect()
}
