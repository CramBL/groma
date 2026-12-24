use groma_model::{InvalidLabelNameError, LabelDefinition, LabelName, LabelPrefix, PackageLabels};

pub(crate) fn package_label_definition(
    PackageLabels {
        enabled: _,
        prefix,
        color,
    }: PackageLabels<'_>,
    package_name: &str,
) -> Result<LabelDefinition, InvalidLabelNameError> {
    Ok(LabelDefinition {
        name: LabelName::try_from(format!("{}{package_name}", prefix.as_str()))?,
        color: color.cloned(),
        description: Some(format!("Touches {package_name}")),
    })
}

pub(crate) fn is_package_label(prefix: &LabelPrefix, label: &LabelName) -> bool {
    label
        .as_str()
        .strip_prefix(prefix.as_str())
        .is_some_and(|package_name| !package_name.is_empty())
}
