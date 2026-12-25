use std::io;

use camino::Utf8Path;
use er::{Er, ErContextExt as _, ErResult};
use groma_model::{
    Config, HexColor, LabelDefinition, PackageLabels, PackageLanguage, SchemaVersion,
};

use crate::arguments::{ConfigSourceArguments, ValidateConfigArguments};
use crate::config_file::{read_analysis_config, resolve_config_path};
use crate::output::write_output;
use crate::working_directory::{current_directory, relative_to};

#[derive(Er)]
pub(crate) struct ValidateConfigError;

pub(crate) fn validate_config(
    ValidateConfigArguments {
        config_source: ConfigSourceArguments { config_path },
    }: ValidateConfigArguments,
) -> ErResult<(), ValidateConfigError> {
    let working_directory = current_directory().er(())?;
    let config_path = resolve_config_path(config_path, &working_directory).er(())?;
    let (config, _) = read_analysis_config(&config_path).er(())?;

    let display_path = relative_to(&config_path, &working_directory);
    let description = describe_config(display_path, &config);
    write_output(io::stdout().lock(), &description).er(())
}

fn describe_config(config_path: &Utf8Path, config: &Config) -> String {
    let Config {
        schema_version,
        workspace: _,
        paths: _,
        rust: _,
        python: _,
        typescript: _,
        c: _,
        cpp: _,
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
    for language in PackageLanguage::ALL {
        let PackageLabels {
            enabled,
            prefix,
            color,
        } = config.package_labels(language);
        if !enabled {
            continue;
        }
        let scope = match language {
            PackageLanguage::Rust => "one per crate in the Cargo workspace",
            PackageLanguage::Python => "one per Python project",
            PackageLanguage::TypeScript => "one per TypeScript/JavaScript package",
            PackageLanguage::C => "one per CMake C project",
            PackageLanguage::Cpp => "one per CMake C++ project",
        };
        rows.push([
            format!("{}<{} name>", prefix.as_str(), language.package_noun()),
            format_color(color),
            scope.to_owned(),
        ]);
        for group in config.package_groups(language) {
            rows.push([
                group.label.to_string(),
                format_color(group.color.as_ref()),
                group
                    .description
                    .clone()
                    .unwrap_or_else(|| format!("one per group of {}s", language.package_noun())),
            ]);
        }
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
        output.push_str(line.trim_end());
        output.push('\n');
    }
    output
}

fn format_color(color: Option<&HexColor>) -> String {
    color.map_or_else(String::new, |color| format!("#{}", color.as_str()))
}
