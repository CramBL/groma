#!/usr/bin/env bash
# Print the CHANGELOG.md section for a version, without its heading.
#
# Usage: changelog-section.sh <version> [changelog]
#
# Exits non-zero when the changelog has no section for the version or when
# that section has no content, so callers can treat it as a check.
set -euo pipefail

version="${1:-}"
changelog="${2:-CHANGELOG.md}"

if [ -z "${version}" ]; then
  echo "usage: changelog-section.sh <version> [changelog]" >&2
  exit 2
fi
if [ ! -f "${changelog}" ]; then
  echo "error: ${changelog} not found" >&2
  exit 1
fi

section="$(awk -v version="${version}" '
  BEGIN { heading = "## [" version "]" }
  {
    if (!in_section) {
      if (index($0, heading) == 1) {
        rest = substr($0, length(heading) + 1)
        if (rest == "" || rest ~ /^[[:space:]]/) {
          in_section = 1
        }
      }
      next
    }
    if ($0 ~ /^## /) {
      exit
    }
    print
  }
' "${changelog}")"

if [ -z "$(printf '%s' "${section}" | tr -d '[:space:]')" ]; then
  echo "error: ${changelog} has no content in the section for ${version}" >&2
  exit 1
fi

# Drop blank lines at the start and the end of the section.
printf '%s\n' "${section}" | awk '
  NF { started = 1 }
  started { lines[++count] = $0 }
  END {
    while (count > 0 && lines[count] !~ /[^[:space:]]/) {
      count--
    }
    for (line = 1; line <= count; line++) {
      print lines[line]
    }
  }
'
