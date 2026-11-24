use caliper_model::{HexColor, InvalidLabelNameError, LabelDefinition, LabelName, LabelPrefix};

pub(crate) fn crate_label_definition(
    crate_label_prefix: &LabelPrefix,
    crate_label_color: Option<&HexColor>,
    crate_name: &str,
) -> Result<LabelDefinition, InvalidLabelNameError> {
    Ok(LabelDefinition {
        name: LabelName::try_from(format!("{}{crate_name}", crate_label_prefix.as_str()))?,
        color: crate_label_color.cloned(),
        description: Some(format!("Touches {crate_name}")),
    })
}

pub(crate) fn crate_name_of_label<'label>(
    crate_label_prefix: &LabelPrefix,
    label: &'label LabelName,
) -> Option<&'label str> {
    label
        .as_str()
        .strip_prefix(crate_label_prefix.as_str())
        .filter(|crate_name| !crate_name.is_empty())
}
