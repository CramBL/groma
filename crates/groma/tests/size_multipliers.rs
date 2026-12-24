use groma_test_util::TestRepository;
use indoc::{formatdoc, indoc};
use rstest::rstest;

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

fn effective_size(repository: &TestRepository) -> String {
    repository
        .groma(["dry-run", "--color", "never"])
        .stdout
        .lines()
        .find_map(|line| line.strip_prefix("Effective size: "))
        .unwrap_or_default()
        .to_owned()
}

fn rendered_comment(repository: &TestRepository) -> String {
    repository
        .groma(["dry-run", "--format", "json"])
        .json_string("/publish_decision/plan/comment/body")
}

#[test]
fn weighs_production_and_test_lines_differently() {
    let repository = repository(indoc! {r"
        schema_version = 1

        [rules.size]
        multipliers = { production = 2, tests = 0.3 }
    "});
    repository
        .file("src/gadget.rs", "pub fn gadget() {}\n".repeat(10))
        .file("tests/gadget.rs", "fn check() {}\n".repeat(100))
        .commit("add a gadget");

    assert_eq!(
        effective_size(&repository),
        "110 changed lines, 50 after multipliers -> size/S"
    );
    let comment = rendered_comment(&repository);
    assert!(
        comment.contains(
            "- `size/S`: 110 changed lines, weighted to 50 (`production` 2x, `tests` 0.3x)\n"
        ),
        "{comment}"
    );
}

#[test]
fn counts_every_line_once_by_default() {
    let repository = repository("schema_version = 1\n");
    repository
        .file("src/gadget.rs", "pub fn gadget() {}\n".repeat(10))
        .file("tests/gadget.rs", "fn check() {}\n".repeat(100))
        .commit("add a gadget");

    assert_eq!(effective_size(&repository), "110 changed lines -> size/M");
}

#[test]
fn rounds_the_weighted_total() {
    let repository = repository(indoc! {r"
        schema_version = 1

        [rules.size]
        multipliers = { production = 0.3, tests = 0.3 }
    "});
    repository
        .file("src/gadget.rs", "pub fn gadget() {}\n")
        .file("tests/gadget.rs", "fn check() {}\n")
        .commit("add a gadget");

    assert_eq!(
        effective_size(&repository),
        "2 changed lines, 1 after multipliers -> size/XS"
    );
}

#[rstest]
#[case("production", "src/gadget.txt")]
#[case("tests", "tests/gadget.txt")]
#[case("docs", "docs/gadget.txt")]
#[case("ci", ".github/gadget.txt")]
#[case("tooling", "scripts/gadget.txt")]
#[case("examples", "examples/gadget.txt")]
#[case("benches", "benches/gadget.txt")]
fn weighs_files_by_their_category(#[case] multiplier: &str, #[case] path: &str) {
    let repository = repository(&formatdoc! {r"
        schema_version = 1
        [rules.size.multipliers]
        {multiplier} = 5
    "});
    repository.file(path, "content\n").commit("add a file");

    assert_eq!(
        effective_size(&repository),
        "1 changed line, 5 after multipliers -> size/XS"
    );
}

#[test]
fn weighs_comments() {
    let repository = repository(indoc! {r"
        schema_version = 1

        [rules.size]
        multipliers = { comments = 0 }
    "});
    repository
        .file(
            "src/gadget.rs",
            indoc! {r"
                // A gadget.
                pub fn gadget() {}
            "},
        )
        .commit("add a gadget");

    assert_eq!(
        effective_size(&repository),
        "2 changed lines, 1 after multipliers -> size/XS"
    );
}

#[test]
fn weighs_blank_lines_when_they_count() {
    let repository = repository(indoc! {r"
        schema_version = 1

        [rules.size]
        multipliers = { blank_lines = 0.5 }

        [publish]
        count_blank_lines = true
    "});
    repository
        .file(
            "src/gadget.rs",
            indoc! {r"


                pub fn gadget() {}
            "},
        )
        .commit("add a gadget");

    assert_eq!(
        effective_size(&repository),
        "3 changed lines, 2 after multipliers -> size/XS"
    );
}

#[test]
fn ignores_the_blank_line_multiplier_when_they_do_not_count() {
    let repository = repository(indoc! {r"
        schema_version = 1

        [rules.size]
        multipliers = { blank_lines = 5 }
    "});
    repository
        .file(
            "src/gadget.rs",
            indoc! {r"


                pub fn gadget() {}
            "},
        )
        .commit("add a gadget");

    assert_eq!(effective_size(&repository), "1 changed line -> size/XS");
}

#[rstest]
fn rejects_invalid_multipliers(#[values("-1", "nan", "inf")] multiplier: &str) {
    let repository = repository(&formatdoc! {r"
        schema_version = 1
        [rules.size.multipliers]
        tests = {multiplier}
    "});

    let output = repository.groma(["validate-config"]);

    assert!(
        output.exit_code != 0 && output.stderr.contains("InvalidSizeMultiplierError"),
        "{output}"
    );
}
