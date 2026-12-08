alias c := check
alias l := clippy
alias t := test
alias d := doc

default:
    @just --list

check:
    cargo check --workspace --all-targets

clippy:
    cargo clippy --workspace --all-targets -- --deny warnings

fmt:
    cargo fmt --all --check

test *arguments:
    cargo nextest run --workspace {{ arguments }}

doc:
    RUSTDOCFLAGS="--deny warnings" cargo doc --workspace --no-deps

typos:
    typos

shear:
    cargo shear

msrv:
    cargo msrv verify

osv:
    osv-scanner scan source --recursive .

audit-workflows:
    zizmor --offline --persona=auditor .github/workflows/*.yml examples/github-actions/*.yml

ci: fmt clippy typos shear doc test msrv osv audit-workflows

bump level:
    cargo set-version --workspace --bump {{ level }}
