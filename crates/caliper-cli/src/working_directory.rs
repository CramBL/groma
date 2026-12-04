use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult};

#[derive(Er)]
pub(crate) struct CurrentDirectoryError;

pub(crate) fn current_directory() -> ErResult<Utf8PathBuf, CurrentDirectoryError> {
    let working_directory = std::env::current_dir().er(())?;
    Utf8PathBuf::try_from(working_directory).er(())
}

pub(crate) fn relative_to<'path>(
    path: &'path Utf8Path,
    working_directory: &Utf8Path,
) -> &'path Utf8Path {
    path.strip_prefix(working_directory).unwrap_or(path)
}
