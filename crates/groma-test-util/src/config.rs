/// The configuration of a repository that configures nothing: the schema version alone.
pub const DEFAULT_CONFIG: &str = "schema_version = 1\n";

/// [`DEFAULT_CONFIG`] followed by every section, each after a blank line.
pub fn config(sections: &[&str]) -> String {
    let mut config = String::from(DEFAULT_CONFIG);
    for section in sections {
        config.push('\n');
        config.push_str(section);
    }
    config
}

/// [`config`] over literal sections, each unindented like [`indoc::indoc!`].
///
/// The result is a `&'static str`, so it also works in `const` items and `#[case]` arguments.
#[macro_export]
macro_rules! config {
    ($($section:literal),* $(,)?) => {
        concat!("schema_version = 1\n" $(, "\n", $crate::indoc::indoc!($section))*)
    };
}
