use std::collections::BTreeSet;

use er::{Er, ErContextExt as _, ErResult};
use groma_model::{Area, Config, FileAnalysis, LabelDefinition};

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
    let labels: Vec<LabelDefinition> = areas
        .into_iter()
        .filter_map(|area| {
            let Area::Package { language, name } = area;
            let package_labels = config.package_labels(*language);
            package_labels
                .enabled
                .then(|| package_label_definition(package_labels, name).er(|()| area.clone()))
        })
        .collect::<ErResult<_, _>>()?;
    // Languages configured with the same prefix can have packages of the same name.
    let mut label_names = BTreeSet::new();
    Ok(labels
        .into_iter()
        .filter(|label| label_names.insert(label.name.clone()))
        .collect())
}
