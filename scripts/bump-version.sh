#!/usr/bin/env bash
# Bump the workspace version and roll the Unreleased section of CHANGELOG.md into it.
#
# Usage: bump-version.sh <patch|minor|major>
set -euo pipefail

level="${1:-}"
case "${level}" in
    patch | minor | major) ;;
    *)
        echo "usage: bump-version.sh <patch|minor|major>" >&2
        exit 2
        ;;
esac

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
manifest="${root}/Cargo.toml"
changelog="${root}/CHANGELOG.md"

current="$(awk '
    /^\[workspace\.package\]/ { in_section = 1; next }
    /^\[/ { in_section = 0 }
    in_section && match($0, /^version[[:space:]]*=[[:space:]]*"[0-9]+\.[0-9]+\.[0-9]+"/) {
        version = substr($0, RSTART, RLENGTH)
        gsub(/[^0-9.]/, "", version)
        print version
        exit
    }
' "${manifest}")"
if [ -z "${current}" ]; then
    echo "error: no version found in [workspace.package] of ${manifest}" >&2
    exit 1
fi

IFS=. read -r major minor patch <<< "${current}"
case "${level}" in
    major)
        major=$((major + 1))
        minor=0
        patch=0
        ;;
    minor)
        minor=$((minor + 1))
        patch=0
        ;;
    patch) patch=$((patch + 1)) ;;
esac
version="${major}.${minor}.${patch}"

# Check the changelog before touching anything, so a failed bump leaves no
# half-updated tree behind.
if ! grep -q '^## \[Unreleased\]$' "${changelog}"; then
    echo "error: ${changelog} has no Unreleased section" >&2
    exit 1
fi
if ! "${root}/scripts/changelog-section.sh" Unreleased "${changelog}" > /dev/null; then
    echo "error: the Unreleased section of ${changelog} is empty" >&2
    exit 1
fi

# Every crate inherits the workspace version, so only the workspace version and
# the version requirements of the path dependencies on workspace crates change.
manifest_tmp="$(mktemp)"
changelog_tmp="$(mktemp)"
trap 'rm -f "${manifest_tmp}" "${changelog_tmp}"' EXIT
awk -v version="${version}" '
    /^\[workspace\.package\]/ { in_package = 1; in_dependencies = 0; print; next }
    /^\[workspace\.dependencies\]/ { in_package = 0; in_dependencies = 1; print; next }
    /^\[/ { in_package = 0; in_dependencies = 0 }
    in_package && match($0, /^version[[:space:]]*=/) {
        print "version = \"" version "\""
        next
    }
    in_dependencies && index($0, "path = \"crates/") && match($0, /version = "[^"]*"/) {
        print substr($0, 1, RSTART - 1) "version = \"" version "\"" substr($0, RSTART + RLENGTH)
        next
    }
    { print }
' "${manifest}" > "${manifest_tmp}"
cat "${manifest_tmp}" > "${manifest}"

# Refresh Cargo.lock and fail when the result is not what cargo expects.
cargo metadata --manifest-path "${manifest}" --format-version 1 > /dev/null
cargo metadata --manifest-path "${manifest}" --locked --format-version 1 > /dev/null

awk -v heading="## [${version}] - $(date +%F)" '
    !rolled && $0 == "## [Unreleased]" {
        print
        print ""
        print heading
        rolled = 1
        next
    }
    { print }
' "${changelog}" > "${changelog_tmp}"
cat "${changelog_tmp}" > "${changelog}"

"${root}/scripts/changelog-section.sh" "${version}" "${changelog}" > /dev/null

echo "Bumped ${current} to ${version} and rolled the Unreleased changelog section into it"
