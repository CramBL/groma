/// Writes every `path => content` pair into `$repository` and hands the repository back.
///
/// Each content literal is unindented like [`indoc::indoc!`], so a run of files reads as one
/// block. Content whose exact bytes matter stays a [`TestRepository::file`](crate::TestRepository::file)
/// call.
#[macro_export]
macro_rules! files {
    ($repository:expr, { $($path:expr => $content:literal),* $(,)? }) => {{
        let repository = &$repository;
        $( repository.file($path, $crate::indoc::indoc!($content)); )*
        repository
    }};
}
