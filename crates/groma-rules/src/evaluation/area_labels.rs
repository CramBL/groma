use std::collections::BTreeSet;

use er::{Er, ErContextExt as _, ErResult};
use groma_model::{Area, AreaLabel, Config, FileAnalysis, LabelDefinition};

use crate::package_labels::package_label_definition;

#[derive(Er)]
pub(super) struct AreaLabelError {
    pub(super) area: Area,
}

pub(super) fn area_labels(
    config: &Config,
    files: &[FileAnalysis],
) -> ErResult<Vec<LabelDefinition>, AreaLabelError> {
    let areas: BTreeSet<&Area> = files.iter().flat_map(|file| &file.areas).collect();
    let mut label_names = BTreeSet::new();
    let mut labels = Vec::new();
    for area in areas {
        for area_label in config.area_labels(area) {
            let definition = match area_label {
                AreaLabel::Group { language: _, group } => group.label_definition(),
                AreaLabel::Package {
                    language: _,
                    labels: package_labels,
                    name,
                } => {
                    if !package_labels.enabled {
                        continue;
                    }
                    package_label_definition(package_labels, name).er(|()| area.clone())?
                }
            };
            // Languages configured with the same prefix can have packages of the same name, and
            // several packages can share a group.
            if label_names.insert(definition.name.clone()) {
                labels.push(definition);
            }
        }
    }
    Ok(labels)
}
