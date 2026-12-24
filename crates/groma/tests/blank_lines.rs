use groma_test_util::TestRepository;
use indoc::indoc;
use rstest::rstest;

const DEFAULT_CONFIG: &str = "schema_version = 1\n";
const COUNTING_CONFIG: &str = indoc! {r"
    schema_version = 1

    [publish]
    count_blank_lines = true
"};

fn repository(config: &str) -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", config)
        .file(
            "Cargo.toml",
            indoc! {r#"
                [package]
                name = "widget"
            "#},
        )
        .file("src/lib.rs", "pub fn widget() {}\n")
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

fn rendered_comment(repository: &TestRepository) -> String {
    repository
        .groma(["dry-run", "--format", "json"])
        .json_string("/publish_decision/plan/comment/body")
}

fn dry_run_line(repository: &TestRepository, prefix: &str) -> String {
    repository
        .groma(["dry-run", "--color", "never"])
        .stdout
        .lines()
        .find(|line| line.starts_with(prefix))
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn leaves_blank_lines_out_of_the_table() {
    let repository = repository(DEFAULT_CONFIG);
    repository
        .file(
            "src/gadget.rs",
            indoc! {r"
                // A gadget.


                pub fn gadget() {}
            "},
        )
        .commit("add a gadget");

    let comment = rendered_comment(&repository);

    assert!(
        comment.contains("| **Total** | **+1 / -0** | **0** | **0** | **+1 / -0** |"),
        "{comment}"
    );
}

#[test]
fn counts_blank_lines_under_other_when_configured() {
    let repository = repository(COUNTING_CONFIG);
    repository
        .file(
            "src/gadget.rs",
            indoc! {r"
                // A gadget.


                pub fn gadget() {}
            "},
        )
        .commit("add a gadget");

    let comment = rendered_comment(&repository);

    assert!(
        comment.contains("| **Total** | **+1 / -0** | **0** | **0** | **+3 / -0** |"),
        "{comment}"
    );
    assert!(!comment.contains("Not counted"), "{comment}");
}

#[test]
fn notes_blank_lines_and_ignored_files_together() {
    let repository = repository(DEFAULT_CONFIG);
    repository
        .file(
            "src/gadget.rs",
            indoc! {r"


                pub fn gadget() {}
            "},
        )
        .file(
            "Cargo.lock",
            indoc! {r"
                # lock

            "},
        )
        .commit("add a gadget");

    let comment = rendered_comment(&repository);

    assert!(
        comment.contains("- Not counted: 2 blank lines, `Cargo.lock`\n"),
        "{comment}"
    );
}

#[rstest]
#[case::by_default(DEFAULT_CONFIG, "Effective size: 1 changed line -> size/XS")]
#[case::when_configured(COUNTING_CONFIG, "Effective size: 31 changed lines -> size/S")]
fn counts_blank_lines_toward_size(#[case] config: &str, #[case] effective_size: &str) {
    let repository = repository(config);
    let blank_lines = "\n".repeat(30);
    repository
        .file(
            "src/gadget.rs",
            format!("{blank_lines}pub fn gadget() {{}}\n"),
        )
        .commit("add a gadget");

    assert_eq!(dry_run_line(&repository, "Effective size:"), effective_size);
}

#[rstest]
fn recognizes_blank_lines_in_every_file_type(
    #[values(
        "src/gadget.rs",
        "tests/gadget.rs",
        "tests/gadget.json",
        "docs/gadget.md",
        "scripts/gadget.sh",
        ".github/workflows/gadget.yml"
    )]
    path: &str,
) {
    let repository = repository(DEFAULT_CONFIG);
    repository
        .file(path, "\n  \t\n\r\n")
        .commit("add blank lines");

    assert_eq!(
        dry_run_line(&repository, "Lines changed:"),
        "Lines changed: +0 / -0 prod | +0 / -0 tests | +0 / -0 docs | +0 / -0 comments | +3 / -0 blank"
    );
}

#[test]
fn leaves_out_the_table_when_only_blank_lines_changed() {
    let repository = repository(DEFAULT_CONFIG);
    repository
        .file(
            "src/lib.rs",
            indoc! {r"

                pub fn widget() {}
            "},
        )
        .commit("add a blank line");

    let comment = rendered_comment(&repository);

    assert!(!comment.contains("**Total**"), "{comment}");
    assert!(
        comment.contains("- Not counted: 1 blank line\n"),
        "{comment}"
    );
}
