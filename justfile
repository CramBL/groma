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

# Bump the version on a release branch and open a pull request; merge it, then run `just tag`
release level="":
    #!/usr/bin/env bash
    set -euo pipefail

    level={{ quote(level) }}
    if [ -z "${level}" ]; then
        read -r -p "Bump level (patch/minor/major): " level || {
            echo "error: no bump level given" >&2
            exit 1
        }
    fi
    level="$(printf '%s' "${level}" | tr '[:upper:]' '[:lower:]')"
    case "${level}" in
        patch | minor | major) ;;
        *)
            echo "error: '${level}' is not a bump level; expected patch, minor or major" >&2
            exit 1
            ;;
    esac

    [ -z "$(git status --porcelain)" ] || { echo "error: the working tree is not clean" >&2; exit 1; }
    branch="$(git rev-parse --abbrev-ref HEAD)"
    [ "${branch}" = "trunk" ] || { echo "error: run this from trunk, not '${branch}'" >&2; exit 1; }
    git fetch --quiet origin trunk
    [ "$(git rev-parse HEAD)" = "$(git rev-parse origin/trunk)" ] || {
        echo "error: trunk differs from origin/trunk; pull or push first" >&2
        exit 1
    }

    current="$(cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | select(.name == "groma") | .version')"
    if ! git ls-remote --exit-code --tags origin "refs/tags/v${current}" > /dev/null 2>&1; then
        echo "error: v${current} is not tagged yet; release it with 'just tag' before bumping" >&2
        exit 1
    fi

    command -v cargo-set-version > /dev/null || {
        echo "error: 'cargo set-version' needs cargo-edit; install it with 'cargo install cargo-edit'" >&2
        exit 1
    }
    command -v gh > /dev/null || { echo "error: 'gh' is not installed" >&2; exit 1; }

    cargo set-version --workspace --bump "${level}"
    cargo metadata --format-version 1 > /dev/null
    cargo metadata --locked --format-version 1 > /dev/null
    version="$(cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | select(.name == "groma") | .version')"

    release_branch="release/v${version}"
    git switch --create "${release_branch}"
    git commit --all --message "Bump version to ${version}"
    git push --set-upstream origin "${release_branch}"
    gh pr create --base trunk --head "${release_branch}" \
        --title "Bump version to ${version}" \
        --body "Bumps the workspace version from ${current} to ${version} with 'just release ${level}'. Merge this pull request once CI is green, then run 'just tag' on trunk to publish the release."

    echo
    echo "Next: wait for CI on the pull request, merge it, then run 'just tag' on trunk."

# Tag the version on trunk and push the tag, which starts the release workflow
tag:
    #!/usr/bin/env bash
    set -euo pipefail

    [ -z "$(git status --porcelain)" ] || { echo "error: the working tree is not clean" >&2; exit 1; }
    branch="$(git rev-parse --abbrev-ref HEAD)"
    [ "${branch}" = "trunk" ] || { echo "error: run this from trunk, not '${branch}'" >&2; exit 1; }
    git fetch --quiet origin trunk --tags
    [ "$(git rev-parse HEAD)" = "$(git rev-parse origin/trunk)" ] || {
        echo "error: trunk differs from origin/trunk; pull or push first" >&2
        exit 1
    }

    version="$(cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | select(.name == "groma") | .version')"
    tag="v${version}"
    if git rev-parse --verify --quiet "refs/tags/${tag}" > /dev/null \
        || git ls-remote --exit-code --tags origin "refs/tags/${tag}" > /dev/null 2>&1; then
        echo "error: tag ${tag} already exists" >&2
        exit 1
    fi
    scripts/changelog-section.sh "${version}" > /dev/null || {
        echo "error: CHANGELOG.md needs a section for ${tag} before tagging" >&2
        exit 1
    }

    sha="$(git rev-parse HEAD)"
    conclusion="$(gh run list --commit "${sha}" --workflow ci.yml --limit 1 --json conclusion --jq '.[0].conclusion // ""')"
    url="$(gh run list --commit "${sha}" --workflow ci.yml --limit 1 --json url --jq '.[0].url // ""')"
    if [ "${conclusion}" != "success" ]; then
        echo "error: CI for $(git rev-parse --short HEAD) is '${conclusion:-not run yet}'; wait for a successful run before tagging${url:+ (${url})}" >&2
        exit 1
    fi

    read -r -p "Create and push tag ${tag} at $(git rev-parse --short HEAD)? [y/N] " reply || reply=""
    case "${reply}" in
        y | Y | yes | Yes) ;;
        *)
            echo "Aborted; nothing was tagged"
            exit 1
            ;;
    esac

    git tag --annotate "${tag}" --message "groma ${tag}"
    git push origin "${tag}"
    echo "Pushed ${tag}; the release workflow is running at https://github.com/$(gh repo view --json nameWithOwner --jq .nameWithOwner)/actions/workflows/release.yml"
