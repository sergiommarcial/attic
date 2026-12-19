#!/bin/sh
# Usage: collect-bottles.sh <tag> <dir>
# Downloads the bottle JSON files attached to the release for <tag> into <dir>
# and prints the path of each one whose tarball can be downloaded from the
# release URL with the sha256 the JSON gives, one per line. A bottle that fails
# either test is left out with a warning on stderr. A failing `gh` is an error:
# it must not read as "no bottles".
set -eu

tag=${1:?usage: collect-bottles.sh <tag> <dir>}
dir=${2:?usage: collect-bottles.sh <tag> <dir>}
case $tag in
    v*) ;;
    *) echo "tag $tag does not start with v" >&2; exit 1 ;;
esac

root="https://github.com/sergiommarcial/attic/releases/download/$tag"

sha256() {
    if command -v sha256sum > /dev/null 2>&1; then
        sha256sum "$1" | cut -d' ' -f1
    else
        shasum -a 256 "$1" | cut -d' ' -f1
    fi
}

# Not inside the for line: a failure here must stop the script.
names=$(gh release view "$tag" --json assets --jq '.assets[].name | select(endswith(".bottle.json"))')
for name in $names; do
    gh release download "$tag" --pattern "$name" --dir "$dir"
done

for json in "$dir"/*.bottle.json; do
    [ -e "$json" ] || continue
    file=$(jq -r '.[] | .bottle.tags | to_entries[0].value.filename' "$json")
    want=$(jq -r '.[] | .bottle.tags | to_entries[0].value.sha256' "$json")
    case $file in
        */* | "" | null) echo "::warning::$json names no usable file; left out of the formula" >&2; continue ;;
    esac
    if ! curl -fsSL -o "$dir/$file" "$root/$file"; then
        echo "::warning::$file is not downloadable from the release; left out of the formula" >&2
        continue
    fi
    got=$(sha256 "$dir/$file")
    if [ "$got" != "$want" ]; then
        echo "::warning::$file has sha256 $got, not $want; left out of the formula" >&2
        continue
    fi
    echo "$json"
done
