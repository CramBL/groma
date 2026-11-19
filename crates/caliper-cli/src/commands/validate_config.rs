use std::fmt::Write as _;

use caliper_model::{Config, HexColor, LabelDefinition, SchemaVersion, WorkspaceConfig};
use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult};

use crate::arguments::{ConfigSourceArguments, ValidateConfigArguments};
use crate::config_file::{read_config, resolve_config_path};

#[derive(Er)]
pub(crate) struct ValidateConfigError;

pub(crate) fn validate_config(
    ValidateConfigArguments {
        config_source: ConfigSourceArguments { config_path },
    }: ValidateConfigArguments,
) -> ErResult<(), ValidateConfigError> {
    let working_directory = current_directory().er(())?;
    let config_path = resolve_config_path(config_path, &working_directory).er(())?;
    let config = read_config(&config_path).er(())?;
    let display_path = config_path
        .strip_prefix(&working_directory)
        .unwrap_or(&config_path);
    print!("{}", describe_config(display_path, &config));
    Ok(())
}

#[derive(Er)]
pub(crate) struct CurrentDirectoryError;

fn current_directory() -> ErResult<Utf8PathBuf, CurrentDirectoryError> {
    let working_directory = std::env::current_dir().er(())?;
    Utf8PathBuf::try_from(working_directory).er(())
}

fn describe_config(config_path: &Utf8Path, config: &Config) -> String {
    let Config {
        schema_version,
        workspace,
        paths: _,
        rust: _,
        rules: _,
        publish: _,
    } = config;
    let schema_version = match schema_version {
        SchemaVersion::V1 => 1,
    };
    let mut rows: Vec<[String; 3]> = config
        .static_managed_labels()
        .into_iter()
        .map(
            |LabelDefinition {
                 name,
                 color,
                 description,
             }| {
                [
                    name.to_string(),
                    format_color(color.as_ref()),
                    description.unwrap_or_default(),
                ]
            },
        )
        .collect();
    let WorkspaceConfig {
        auto_discover_cargo,
        crate_label_prefix,
        crate_label_color,
    } = workspace;
    if *auto_discover_cargo {
        rows.push([
            format!("{}<crate name>", crate_label_prefix.as_str()),
            format_color(crate_label_color.as_ref()),
            "one per crate in the Cargo workspace".to_owned(),
        ]);
    }

    let name_width = rows
        .iter()
        .map(|[name, _, _]| name.chars().count())
        .max()
        .unwrap_or(0);
    let color_width = rows
        .iter()
        .map(|[_, color, _]| color.len())
        .max()
        .unwrap_or(0);
    let mut output =
        format!("Config: {config_path} (schema v{schema_version})\n\nManaged labels:\n");
    for [name, color, description] in rows {
        let line = format!("  {name:<name_width$}  {color:<color_width$}  {description}");
        writeln!(output, "{}", line.trim_end()).expect("writing to a String cannot fail");
    }
    output
}

fn format_color(color: Option<&HexColor>) -> String {
    color.map_or_else(String::new, |color| format!("#{}", color.as_str()))
}
