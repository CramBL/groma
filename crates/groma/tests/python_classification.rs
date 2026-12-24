use groma_test_util::TestRepository;
use indoc::indoc;

const LOCK_FILE: &str = indoc! {r"
    version = 1
"};
const DEFAULT_CONFIG: &str = indoc! {r"
    schema_version = 1
"};

fn repository() -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", DEFAULT_CONFIG)
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

fn lines_changed(repository: &TestRepository) -> String {
    repository
        .groma(["dry-run", "--color", "never"])
        .stdout
        .lines()
        .find_map(|line| line.strip_prefix("Lines changed: "))
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn separates_docstrings_and_comments_from_code() {
    let repository = repository();
    repository
        .file(
            "shapes.py",
            indoc! {r#"
                """Shapes."""

                # Units are meters.
                class Square:
                    """A square."""

                    def area(self) -> int:
                        """Return the area.

                        In square meters.
                        """
                        return self.width**2  # not cached
            "#},
        )
        .commit("add shapes");

    assert_eq!(
        lines_changed(&repository),
        "+3 / -0 prod | +0 / -0 tests | +5 / -0 docs | +1 / -0 comments | +3 / -0 blank"
    );
}

#[test]
fn finds_docstrings_below_comments_and_in_raw_or_joined_strings() {
    let repository = repository();
    repository
        .file(
            "shapes.py",
            indoc! {r#"
                #!/usr/bin/env python3
                r"""Shapes."""
                async def area():
                    "Return " "the area."
            "#},
        )
        .commit("add shapes");

    assert_eq!(
        lines_changed(&repository),
        "+1 / -0 prod | +0 / -0 tests | +2 / -0 docs | +1 / -0 comments | +0 / -0 blank"
    );
}

#[test]
fn counts_other_strings_as_code() {
    let repository = repository();
    repository
        .file(
            "query.py",
            indoc! {r#"
                LIMIT = 1
                """Not a docstring."""
                QUERY = """
                # not a comment
                select *\n
                """
                def run():
                    f"""Not a docstring {LIMIT}."""
                if LIMIT:
                    """Not a docstring."""
                def encode():
                    b"""Not a docstring."""
            "#},
        )
        .commit("add a query");

    assert_eq!(
        lines_changed(&repository),
        "+12 / -0 prod | +0 / -0 tests | +0 / -0 docs | +0 / -0 comments | +0 / -0 blank"
    );
}

#[test]
fn classifies_type_stubs() {
    let repository = repository();
    repository
        .file(
            "shapes.pyi",
            indoc! {r"
                # Generated.
                def area() -> int: ...
            "},
        )
        .commit("add a stub");

    assert_eq!(
        lines_changed(&repository),
        "+1 / -0 prod | +0 / -0 tests | +0 / -0 docs | +1 / -0 comments | +0 / -0 blank"
    );
}

#[test]
fn separates_docstrings_from_code_in_test_files() {
    let repository = repository();
    repository
        .file(
            "test_shapes.py",
            indoc! {r#"
                """Tests the shapes."""
                def test_area():
                    assert True
            "#},
        )
        .commit("test shapes");

    assert_eq!(
        lines_changed(&repository),
        "+0 / -0 prod | +2 / -0 tests | +1 / -0 docs | +0 / -0 comments | +0 / -0 blank"
    );
}

#[test]
fn reports_syntax_errors_near_the_changed_lines() {
    let repository = repository();
    repository
        .file(
            "broken.py",
            indoc! {r"
                def broken(:
                    return 1
            "},
        )
        .commit("add broken code");

    let parse_notices = repository
        .groma(["dry-run", "--format", "json"])
        .json_pretty("/report/files/0/content/parse_notices");

    assert!(
        parse_notices.contains("syntax error near line 1"),
        "{parse_notices}"
    );
}

#[test]
fn leaves_python_lock_files_out_of_the_size() {
    let repository = repository();
    repository
        .file("uv.lock", LOCK_FILE)
        .file("pylock.toml", LOCK_FILE)
        .file("pylock.dev.toml", LOCK_FILE)
        .file("poetry.lock", LOCK_FILE)
        .commit("lock dependencies");

    assert_eq!(
        lines_changed(&repository),
        "+0 / -0 prod | +0 / -0 tests | +0 / -0 docs | +0 / -0 comments | +0 / -0 blank"
    );
}
