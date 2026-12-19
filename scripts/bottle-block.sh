#!/bin/sh
# Usage: bottle-block.sh <tag> <bottle.json>...
# Prints the formula's `bottle do` block from the files `brew bottle --json`
# wrote, one per build. Refuses anything that does not describe this tag's own
# release assets: the formula points users at what it prints.
set -eu

tag=${1:?usage: bottle-block.sh <tag> <bottle.json>...}
shift
case $tag in
    v*) ;;
    *) echo "tag $tag does not start with v" >&2; exit 1 ;;
esac
if [ "$#" -eq 0 ]; then
    echo "no bottle files given" >&2
    exit 1
fi

version=${tag#v}
root="https://github.com/sergiommarcial/attic/releases/download/$tag"
rows=$(mktemp)
trap 'rm -f "$rows"' EXIT

for file in "$@"; do
    if [ ! -f "$file" ]; then
        echo "bottle file $file does not exist" >&2
        exit 1
    fi
    # One row per tag: <tag> <cellar> <sha256>. Every field is checked here, since
    # the values end up inside Ruby source.
    if ! jq -er --arg version "$version" --arg root "$root" '
        if length != 1 then error("expected one formula")
        else (.[] | .bottle) as $b
        | if $b.root_url != $root then error("root_url \($b.root_url) is not \($root)")
          elif ($b.cellar | test("^(any|any_skip_relocation|/[A-Za-z0-9_./-]+)$") | not) then error("cellar \($b.cellar) is not allowed")
          elif ($b.tags | length) == 0 then error("no tags")
          else $b.tags | to_entries[]
            | if (.key | test("^[a-z0-9_]+$") | not) then error("bad tag name \(.key)")
              elif (.value.sha256 | test("^[0-9a-f]{64}$") | not) then error("sha256 of \(.key) is not 64 lowercase hex characters")
              elif .value.filename != "attic-\($version).\(.key).bottle.tar.gz" then error("filename \(.value.filename) is not attic-\($version).\(.key).bottle.tar.gz")
              else "\(.key) \($b.cellar) \(.value.sha256)" end
          end
        end' "$file" >> "$rows" 2> "$rows.err"; then
        echo "$file: $(cat "$rows.err")" >&2
        rm -f "$rows.err"
        exit 1
    fi
    rm -f "$rows.err"
done

sort -o "$rows" "$rows"
if [ "$(cut -d' ' -f1 "$rows" | uniq -d | wc -l)" -ne 0 ]; then
    echo "two bottle files give the same tag: $(cut -d' ' -f1 "$rows" | uniq -d | head -1)" >&2
    exit 1
fi

echo "  bottle do"
echo "    root_url \"$root\""
while read -r btag cellar sha; do
    case $cellar in
        /*) cellar="\"$cellar\"" ;;
        *) cellar=":$cellar" ;;
    esac
    echo "    sha256 cellar: $cellar, $btag: \"$sha\""
done < "$rows"
echo "  end"
