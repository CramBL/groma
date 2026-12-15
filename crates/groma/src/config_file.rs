use std::fs;

use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult, er_bail};
use groma_analyze::RevisionRangeAnalyzer;
use groma_model::Config;

const CANDIDATE_RELATIVE_PATHS: [&str; 2] = [".github/groma.toml", ".groma.toml"];

#[derive(Er)]
pub(crate) enum ResolveConfigPathError {
    NotFound { searched_paths: Vec<Utf8PathBuf> },
    Inaccessible { path: Utf8PathBuf },
}

pub(crate) fn resolve_config_path(
    explicit_config_path: Option<Utf8PathBuf>,
    working_directory: &Utf8Path,
) -> ErResult<Utf8PathBuf, ResolveConfigPathError> {
    if let Some(explicit_config_path) = explicit_config_path {
        return Ok(explicit_config_path);
    }

    let mut repository_root = None;
    for directory in working_directory.ancestors() {
        let marker = directory.join(".git");
        if marker
            .try_exists()
            .er(|| ResolveConfigPathError::inaccessible(&marker))?
        {
            repository_root = Some(directory);
            break;
        }
    }
    let search_directories: Vec<&Utf8Path> = match repository_root {
        Some(repository_root) => vec![repository_root],
        None => working_directory.ancestors().collect(),
    };

    let mut searched_paths = Vec::new();
    for directory in search_directories {
        for relative_path in CANDIDATE_RELATIVE_PATHS {
            let candidate = directory.join(relative_path);
            tracing::debug!(%candidate, "checking for config file");
            if candidate
                .try_exists()
                .er(|| ResolveConfigPathError::inaccessible(&candidate))?
            {
                return Ok(candidate);
            }
            searched_paths.push(candidate);
        }
    }
    er_bail!(ResolveConfigPathError::not_found(searched_paths));
}

#[derive(Er)]
pub(crate) struct ReadConfigError {
    pub(crate) path: Utf8PathBuf,
}

pub(crate) fn read_config(path: &Utf8Path) -> ErResult<Config, ReadConfigError> {
    let toml_text = fs::read_to_string(path).er(path)?;
    Config::from_toml_str(&toml_text).er(path)
}

pub(crate) fn read_analysis_config(
    path: &Utf8Path,
) -> ErResult<(Config, RevisionRangeAnalyzer), ReadConfigError> {
    let config = read_config(path)?;
    let analyzer = RevisionRangeAnalyzer::new(&config).er(path)?;

    Ok((config, analyzer))
}
