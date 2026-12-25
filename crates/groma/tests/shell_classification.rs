use groma_test_util::{DEFAULT_CONFIG, TestRepository};
use indoc::indoc;

fn repository() -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", DEFAULT_CONFIG)
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

#[test]
fn separates_shell_comments_from_commands_and_keeps_shebang_and_heredoc() {
    let repository = repository();
    repository
        .file(
            "scripts/check.sh",
            indoc! {r"
                #!/usr/bin/env bash
                # Run formatting and lint checks.
                set -euo pipefail # strict mode
                cat <<'EOF'
                # not a comment inside heredoc
                hello
                EOF
            "},
        )
        .commit("add check.sh");

    let output = repository.dry_run();
    assert_eq!(
        output.text_after("Lines changed: "),
        "+0 / -0 prod | +0 / -0 tests | +0 / -0 docs | +6 / -0 tooling | +1 / -0 comments | +0 / -0 blank"
    );
    assert!(
        !output.stdout.contains("syntax error"),
        "Shell script should parse without notices:\n{output}"
    );
}
