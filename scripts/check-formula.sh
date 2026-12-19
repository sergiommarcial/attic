#!/bin/sh
# Renders the formula with a placeholder hash into a throwaway tap and runs
# brew style and brew audit on it, with and without a bottle block, so a broken
# formula fails before release.
# Usage: check-formula.sh [template]
set -eu

here=$(cd "$(dirname "$0")" && pwd)
tap=attic-ci/check
export HOMEBREW_NO_AUTO_UPDATE=1

brew untap "$tap" > /dev/null 2>&1 || true
brew tap-new --no-git "$tap" > /dev/null
trap 'brew untap "$tap" > /dev/null 2>&1 || true' EXIT
brew trust "$tap" > /dev/null
dir="$(brew --repository)/Library/Taps/attic-ci/homebrew-check"
zeros=$(printf '%64s' '' | tr ' ' 0)
sh "$here/render-formula.sh" v0.0.0 "$zeros" ${1:+"$1"} > "$dir/Formula/attic.rb"
brew style "$tap/attic"
brew audit --strict "$tap/attic"

# The same formula with a bottle block, as the release writes it.
bottle=$(mktemp)
trap 'brew untap "$tap" > /dev/null 2>&1 || true; rm -f "$bottle"' EXIT
jq -n --arg sha "$zeros" '{"attic-ci/check/attic": {bottle: {
    root_url: "https://github.com/sergiommarcial/attic/releases/download/v0.0.0",
    cellar: "any_skip_relocation", rebuild: 0,
    tags: {arm64_tahoe: {filename: "attic-0.0.0.arm64_tahoe.bottle.tar.gz", sha256: $sha}}}}}' > "$bottle"
sh "$here/render-formula.sh" -b "$bottle" v0.0.0 "$zeros" ${1:+"$1"} > "$dir/Formula/attic.rb"
brew style "$tap/attic"
brew audit --strict "$tap/attic"
