mod file_diff;
mod repository;

pub use file_diff::NonUtf8PathError;
pub use repository::{GitVcs, OpenRepositoryError};
