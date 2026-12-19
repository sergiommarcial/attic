#!/bin/sh
# Usage: render-formula.sh [-b bottle.json]... <tag> <sha256> [template]
# Prints the Homebrew formula for <tag>, built from GitHub's source tarball.
# Each -b names a file `brew bottle --json` wrote; with none, the formula has no
# bottle block and Homebrew builds from source. With some, the formula keeps its
# url and build dependency, so a system without a bottle still builds.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
usage="usage: render-formula.sh [-b bottle.json]... <tag> <sha256> [template]"
bottles=$(mktemp)
trap 'rm -f "$bottles"' EXIT

while getopts b: opt; do
    case $opt in
        b) printf '%s\n' "$OPTARG" >> "$bottles" ;;
        *) echo "$usage" >&2; exit 1 ;;
    esac
done
shift $((OPTIND - 1))

tag=${1:?$usage}
sha=${2-}
template=${3:-$here/../packaging/homebrew/attic.rb.in}

case $tag in
    v*) ;;
    *) echo "tag $tag does not start with v" >&2; exit 1 ;;
esac
if ! printf '%s' "$sha" | grep -Eqx '[0-9a-f]{64}'; then
    echo "sha256 '$sha' is not 64 lowercase hex characters" >&2
    exit 1
fi

block=$(mktemp)
trap 'rm -f "$bottles" "$block"' EXIT
if [ -s "$bottles" ]; then
    # shellcheck disable=SC2046  # file names are split on lines below
    set -- "$tag" $(tr '\n' ' ' < "$bottles")
    sh "$here/bottle-block.sh" "$@" > "$block"
    echo >> "$block"
fi

url="https://github.com/sergiommarcial/attic/archive/refs/tags/$tag.tar.gz"
sed -e "s|@URL@|$url|" -e "s|@SHA256@|$sha|" "$template" |
    awk -v block="$block" '
        /^  @BOTTLE@$/ { while ((getline line < block) > 0) print line; next }
        { print }'
