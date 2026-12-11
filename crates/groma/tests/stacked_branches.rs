use groma_test_util::TestRepository;
use indoc::indoc;

fn three_level_stack() -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", "schema_version = 1\n")
        .file("src/main.rs", "fn main() {}\n")
        .commit("base")
        .checkout_new_branch("feature-a")
        .file("src/a.rs", "pub fn a() {}\n")
        .commit("add a")
        .checkout_new_branch("feature-b")
        .file(
            "src/b.rs",
            indoc! {r"
                pub fn b() {}
                pub fn b2() {}
                "},
        )
        .commit("add b")
        .checkout_new_branch("feature-c")
        .file(
            "src/c.rs",
            indoc! {r"
                pub fn c() {}
                pub fn c2() {}
                pub fn c3() {}
                "},
        )
        .commit("add c");
    repository
}

fn gh_stack_metadata(merged_branches: &[&str]) -> String {
    let branch_entry = |branch: &str, number: u32| {
        let merged = merged_branches.contains(&branch);
        format!(
            r#"{{ "branch": "{branch}", "base": "0000000000000000000000000000000000000000", "pullRequest": {{ "number": {number}, "merged": {merged} }} }}"#
        )
    };
    format!(
        r#"{{ "schemaVersion": 1, "repository": "example/project", "stacks": [{{ "id": "stack-1", "trunk": {{ "branch": "main", "head": "0000000000000000000000000000000000000000" }}, "branches": [{}, {}, {}] }}] }}"#,
        branch_entry("feature-a", 1),
        branch_entry("feature-b", 2),
        branch_entry("feature-c", 3),
    )
}

#[test]
fn measures_stacked_branch_against_its_parent_from_gh_stack_metadata() {
    let repository = three_level_stack();
    repository
        .gh_stack_metadata(&gh_stack_metadata(&[]))
        .checkout("feature-b");

    insta::assert_snapshot!(repository.groma(["dry-run", "--format", "json"]));
}

#[test]
fn measures_stacked_branch_against_its_parent_from_gh_merge_base_config() {
    let repository = three_level_stack();
    repository
        .git_config("branch.feature-c.gh-merge-base", "feature-b")
        .checkout("feature-c");

    insta::assert_snapshot!(repository.groma(["dry-run", "--format", "json"]));
}

#[test]
fn measures_against_trunk_once_the_parent_is_squash_merged_and_restacked() {
    let repository = three_level_stack();
    repository
        .checkout("main")
        .git(["merge", "--squash", "--quiet", "feature-a"])
        .commit("add a (#1)")
        .git([
            "rebase",
            "--quiet",
            "--onto",
            "main",
            "feature-a",
            "feature-b",
        ])
        .gh_stack_metadata(&gh_stack_metadata(&["feature-a"]));

    insta::assert_snapshot!(repository.groma(["dry-run", "--format", "json"]));
}

#[test]
fn explicit_base_overrides_stack_metadata() {
    let repository = three_level_stack();
    repository
        .gh_stack_metadata(&gh_stack_metadata(&[]))
        .checkout("feature-b");

    insta::assert_snapshot!(repository.groma(["dry-run", "--format", "json", "--base", "main"]));
}
