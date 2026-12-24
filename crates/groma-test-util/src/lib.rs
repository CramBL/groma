#![expect(
    clippy::expect_used,
    reason = "the harness fails the test immediately when its setup fails"
)]
#![expect(
    clippy::missing_panics_doc,
    reason = "the harness panics with a message when test setup fails"
)]
#![expect(
    clippy::must_use_candidate,
    reason = "chaining methods are routinely called as statements"
)]

mod config;
mod files;
mod groma_output;
mod mock_github;
mod test_repository;

/// Re-exported so the `files!` and `config!` macros can unindent their literals.
pub use indoc;

pub use config::{DEFAULT_CONFIG, config};
pub use groma_output::GromaOutput;
pub use mock_github::{MockComment, MockCommentAuthor, MockGitHub, MockPullRequest, MockStack};
pub use test_repository::TestRepository;
