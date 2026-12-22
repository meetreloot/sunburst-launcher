#!/usr/bin/env bash
# Generates a detailed release changelog for the current tag.
# The hand-written part comes from the "## <version>" section of CHANGELOG.md.
# Usage: GITHUB_REF_NAME=v0.0.4 GITHUB_REPOSITORY=owner/repo bash .github/scripts/changelog.sh
set -euo pipefail

TAG="${GITHUB_REF_NAME:?}"
REPO="${GITHUB_REPOSITORY:?}"
VERSION="${TAG#v}"

# Previous tag (by creation date), or the root commit for the first release.
# v0.1.0 was published with a wrong number and is being withdrawn: skip it.
PREV_TAG="$(git tag --sort=-creatordate | grep -Fxv -e "$TAG" -e "v0.1.0" | head -n 1 || true)"
if [ -n "$PREV_TAG" ]; then
  RANGE="$PREV_TAG..$TAG"
  COMPARE_URL="https://github.com/$REPO/compare/$PREV_TAG...$TAG"
else
  RANGE="$TAG"
  PREV_TAG=""
  COMPARE_URL="https://github.com/$REPO/commits/$TAG"
fi

LOG_FORMAT='%s|%h|%an'

section() {
  local title="$1" pattern="$2"
  local lines
  lines="$(git log "$RANGE" --no-merges --pretty=format:"$LOG_FORMAT" | grep -Ei "$pattern" || true)"
  if [ -n "$lines" ]; then
    echo "### $title"
    echo
    while IFS='|' read -r subject hash author; do
      # Strip the conventional-commit prefix for readability.
      clean="$(echo "$subject" | sed -E 's/^[a-zA-Z]+(\([^)]*\))?!?:[[:space:]]*//')"
      echo "- $clean (\`$hash\`) — @$author"
    done <<< "$lines"
    echo
  fi
}

COMMITS_TOTAL="$(git rev-list --no-merges --count "$RANGE")"
CONTRIBUTORS="$(git log "$RANGE" --no-merges --pretty=format:'%an' | sort -u | sed 's/^/@/' | paste -sd ',' - | sed 's/,/, /g')"
DIFFSTAT="$(git diff --shortstat "${PREV_TAG:-$(git rev-list --max-parents=0 HEAD | tail -n 1)}" "$TAG" | sed 's/^ *//')"

cat <<EOF
# BS: Sunburst Launcher $VERSION

EOF

# `tr`: git on Windows runners may check the file out with CRLF line endings.
NOTES="$(tr -d '\r' < CHANGELOG.md | awk -v version="$VERSION" '/^## /{found = ($2 == version); next} found')"
if [ -z "$NOTES" ]; then
  echo "::error::CHANGELOG.md has no section for $VERSION" >&2
  exit 1
fi
printf '%s\n\n' "$NOTES"

cat <<EOF
## Commits

EOF

section "Features"            '^(feat|feature|add)(\(|!|:)'
section "Bug Fixes"           '^fix(\(|!|:)'
section "Performance"         '^perf(\(|!|:)'
section "Refactoring"         '^refactor(\(|!|:)'
section "Documentation"       '^docs?(\(|!|:)'
section "Build & CI"          '^(build|ci|chore)(\(|!|:)'

# Everything that did not match a conventional prefix.
OTHER="$(git log "$RANGE" --no-merges --pretty=format:"$LOG_FORMAT" \
  | grep -Eiv '^(feat|feature|add|fix|perf|refactor|docs?|build|ci|chore)(\(|!|:)' || true)"
if [ -n "$OTHER" ]; then
  echo "### Other Changes"
  echo
  while IFS='|' read -r subject hash author; do
    echo "- $subject (\`$hash\`) — @$author"
  done <<< "$OTHER"
  echo
fi

cat <<EOF
## Release Stats

- Commits: $COMMITS_TOTAL
- Contributors: $CONTRIBUTORS
- Diff: ${DIFFSTAT:-n/a}
- Full changelog: $COMPARE_URL

## Download

| File | Description |
| ---- | ----------- |
| \`SunburstLauncher-Setup-$VERSION.exe\` | Installer (recommended): per-user install, Start Menu shortcut, optional desktop icon, installs WebView2 Runtime if missing |
| \`sunburst-launcher.exe\` | Portable build: run directly, no installation (requires WebView2 Runtime) |
| \`assets.zip\` | All launcher assets: UI files, logo and icons (already embedded in both .exe files) |
| \`SHA256SUMS.txt\` | SHA-256 checksums for all files above |
| \`*.exe.bundle\` | Keyless Sigstore (cosign) signature bundles |

## Verifying signatures

Both executables are signed with keyless Sigstore via GitHub Actions OIDC.
With [cosign](https://docs.sigstore.dev/cosign/installation/) installed:

\`\`\`bash
cosign verify-blob \\
  --bundle SunburstLauncher-Setup-$VERSION.exe.bundle \\
  --certificate-identity "https://github.com/$REPO/.github/workflows/release.yml@refs/tags/$TAG" \\
  --certificate-oidc-issuer "https://token.actions.githubusercontent.com" \\
  SunburstLauncher-Setup-$VERSION.exe
\`\`\`

## Requirements

- Windows 10/11 x64
- Microsoft Edge WebView2 Runtime (preinstalled on up-to-date systems; the setup installs it automatically if missing)
EOF
