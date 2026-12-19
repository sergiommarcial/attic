#!/bin/sh
# Tests check-tag.sh, bottle-block.sh, collect-bottles.sh and render-formula.sh. Run: sh scripts/test-release-scripts.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

fixture="$tmp/Cargo.toml"
cat > "$fixture" <<'EOF'
[workspace]
members = ["crates/a"]

[workspace.package]
version = "0.1.0"
edition = "2024"
EOF

passed=0
failed=0

pass() { passed=$((passed + 1)); }
fail() { failed=$((failed + 1)); echo "FAIL: $*"; }

expect_ok() {
    if "$@" > "$tmp/out" 2> "$tmp/err"; then pass; else fail "expected success: $*"; cat "$tmp/err"; fi
}

expect_fail() {
    if "$@" > "$tmp/out" 2> "$tmp/err"; then fail "expected failure: $*"; else pass; fi
}

repeat() { printf "%$2s" '' | tr ' ' "$1"; }

check="$here/check-tag.sh"
render="$here/render-formula.sh"

expect_ok sh "$check" v0.1.0 "$fixture"
if [ "$(cat "$tmp/out")" = "0.1.0" ]; then pass; else fail "check-tag prints the version"; fi
expect_fail sh "$check" 0.1.0 "$fixture"
expect_fail sh "$check" v0.1 "$fixture"
expect_fail sh "$check" v0.1.0-rc1 "$fixture"
expect_fail sh "$check" v0.2.0 "$fixture"
if grep -q 'v0.2.0' "$tmp/err" && grep -q '0.1.0' "$tmp/err"; then pass; else fail "mismatch names both versions"; fi

sha=$(repeat a 64)
expect_ok sh "$render" v0.1.0 "$sha"
out=$(cat "$tmp/out")
if printf '%s\n' "$out" | grep -qx '  url "https://github.com/sergiommarcial/attic/archive/refs/tags/v0.1.0.tar.gz"'; then pass; else fail "formula url"; fi
if printf '%s\n' "$out" | grep -qx "  sha256 \"$sha\""; then pass; else fail "formula sha256"; fi
if printf '%s\n' "$out" | grep -q '@'; then fail "placeholder left in formula"; else pass; fi
if [ "$out" = "$(sh "$render" v0.1.0 "$sha")" ]; then pass; else fail "same inputs, same output"; fi
expect_fail sh "$render" v0.1.0 ""
expect_fail sh "$render" v0.1.0 "$(repeat A 64)"
expect_fail sh "$render" v0.1.0 "$(repeat a 63)"
expect_fail sh "$render" 0.1.0 "$sha"

# --- bottles: brew bottle --json files in, a bottle block out ---
block="$here/bottle-block.sh"
root="https://github.com/sergiommarcial/attic/releases/download/v0.1.0"
shaa=$(repeat a 64)
shab=$(repeat b 64)

# bottle_json FILE TAG SHA [ROOT] [FILENAME] [CELLAR]
bottle_json() {
    jq -n --arg tag "$2" --arg sha "$3" --arg root "${4:-$root}" \
        --arg file "${5:-attic-0.1.0.$2.bottle.tar.gz}" --arg cellar "${6:-any_skip_relocation}" \
        '{"attic-ci/check/attic": {bottle: {root_url: $root, cellar: $cellar, rebuild: 0,
          tags: {($tag): {filename: $file, sha256: $sha}}}}}' > "$1"
}

bottle_json "$tmp/tahoe.json" arm64_tahoe "$shaa"
bottle_json "$tmp/sequoia.json" arm64_sequoia "$shab"

expect_ok sh "$block" v0.1.0 "$tmp/tahoe.json" "$tmp/sequoia.json"
want=$(printf '%s\n' \
    '  bottle do' \
    "    root_url \"$root\"" \
    "    sha256 cellar: :any_skip_relocation, arm64_sequoia: \"$shab\"" \
    "    sha256 cellar: :any_skip_relocation, arm64_tahoe: \"$shaa\"" \
    '  end')
if [ "$(cat "$tmp/out")" = "$want" ]; then pass; else fail "bottle block, sorted by tag"; cat "$tmp/out"; fi
expect_ok sh "$block" v0.1.0 "$tmp/sequoia.json" "$tmp/tahoe.json"
if [ "$(cat "$tmp/out")" = "$want" ]; then pass; else fail "bottle block does not depend on file order"; fi

bottle_json "$tmp/path.json" arm64_tahoe "$shaa" "$root" "" /opt/homebrew/Cellar
expect_ok sh "$block" v0.1.0 "$tmp/path.json"
if grep -qx "    sha256 cellar: \"/opt/homebrew/Cellar\", arm64_tahoe: \"$shaa\"" "$tmp/out"; then pass; else fail "a cellar path is quoted"; fi

expect_fail sh "$block" v0.1.0
expect_fail sh "$block" 0.1.0 "$tmp/tahoe.json"
expect_fail sh "$block" v0.1.0 "$tmp/missing.json"
printf 'not json' > "$tmp/bad.json"
expect_fail sh "$block" v0.1.0 "$tmp/bad.json"
expect_fail sh "$block" v0.1.0 "$tmp/tahoe.json" "$tmp/tahoe.json"
bottle_json "$tmp/short.json" arm64_tahoe "$(repeat a 63)"
expect_fail sh "$block" v0.1.0 "$tmp/short.json"
bottle_json "$tmp/upper.json" arm64_tahoe "$(repeat A 64)"
expect_fail sh "$block" v0.1.0 "$tmp/upper.json"
bottle_json "$tmp/root.json" arm64_tahoe "$shaa" "https://example.com/v0.1.0"
expect_fail sh "$block" v0.1.0 "$tmp/root.json"
if grep -q 'example.com' "$tmp/err"; then pass; else fail "a foreign root_url is named in the error"; fi
bottle_json "$tmp/other-tag.json" arm64_tahoe "$shaa" "https://github.com/sergiommarcial/attic/releases/download/v0.2.0"
expect_fail sh "$block" v0.1.0 "$tmp/other-tag.json"
bottle_json "$tmp/file.json" arm64_tahoe "$shaa" "$root" attic-0.2.0.arm64_tahoe.bottle.tar.gz
expect_fail sh "$block" v0.1.0 "$tmp/file.json"
bottle_json "$tmp/evil-tag.json" 'arm64_tahoe: "x"' "$shaa" "$root" 'attic-0.1.0.arm64_tahoe: "x".bottle.tar.gz'
expect_fail sh "$block" v0.1.0 "$tmp/evil-tag.json"
bottle_json "$tmp/cellar.json" arm64_tahoe "$shaa" "$root" "" 'x", y: "z'
expect_fail sh "$block" v0.1.0 "$tmp/cellar.json"
printf '{}' > "$tmp/empty.json"
expect_fail sh "$block" v0.1.0 "$tmp/empty.json"

# render-formula.sh with and without -b
expect_ok sh "$render" v0.1.0 "$sha"
plain=$(cat "$tmp/out")
if printf '%s\n' "$plain" | grep -q 'bottle'; then fail "no bottles, no bottle block"; else pass; fi
expect_ok sh "$render" -b "$tmp/tahoe.json" -b "$tmp/sequoia.json" v0.1.0 "$sha"
withb=$(cat "$tmp/out")
if printf '%s\n' "$withb" | grep -qx '  bottle do'; then pass; else fail "bottle block in the formula"; fi
if printf '%s\n' "$withb" | grep -q '@'; then fail "placeholder left in bottled formula"; else pass; fi
lic=$(printf '%s\n' "$withb" | grep -n '^  license' | cut -d: -f1)
bot=$(printf '%s\n' "$withb" | grep -n '^  bottle do' | cut -d: -f1)
dep=$(printf '%s\n' "$withb" | grep -n '^  depends_on' | head -1 | cut -d: -f1)
if [ "$lic" -lt "$bot" ] && [ "$bot" -lt "$dep" ]; then pass; else fail "bottle sits between license and depends_on"; fi
if [ "$(printf '%s\n' "$withb" | grep -c '^  url ')" -eq 1 ] && printf '%s\n' "$withb" | grep -q 'depends_on "rust" => :build'; then pass; else fail "a bottled formula still builds from source"; fi
without=$(printf '%s\n' "$withb" | awk '/^  bottle do$/ {skip=1} !skip {print} /^  end$/ && skip {skip=0; getline}')
if [ "$without" = "$plain" ]; then pass; else fail "a bottled formula differs from the plain one only by the block"; fi
expect_fail sh "$render" -b "$tmp/root.json" v0.1.0 "$sha"
expect_fail sh "$render" -b "$tmp/missing.json" v0.1.0 "$sha"

# --- collect-bottles.sh: only bottles whose release asset has the JSON's hash ---
collect="$here/collect-bottles.sh"
rel="$tmp/release"
stubs="$tmp/stubs"
mkdir -p "$rel" "$stubs"
# gh and curl serve $REL as the release; REL_FAIL=1 makes gh fail like an API error.
cat > "$stubs/gh" <<'STUB'
#!/bin/sh
[ -z "${REL_FAIL-}" ] || { echo "gh: HTTP 502" >&2; exit 1; }
case "$1 $2" in
    "release view") ls "$REL" | grep '\.bottle\.json$' || true ;;
    "release download")
        shift 3
        pattern=""; dir=""
        while [ "$#" -gt 0 ]; do
            case $1 in
                --pattern) pattern=$2; shift ;;
                --dir) dir=$2; shift ;;
            esac
            shift
        done
        cp "$REL/$pattern" "$dir/$pattern" ;;
    *) echo "unexpected gh call: $*" >&2; exit 1 ;;
esac
STUB
cat > "$stubs/curl" <<'STUB'
#!/bin/sh
out=""; url=""
while [ "$#" -gt 0 ]; do
    case $1 in
        -o) out=$2; shift ;;
        -*) ;;
        *) url=$1 ;;
    esac
    shift
done
case $url in
    "https://github.com/sergiommarcial/attic/releases/download/v0.1.0/"*) ;;
    *) exit 22 ;;
esac
file=${url##*/}
[ -f "$REL/$file" ] || exit 22
cp "$REL/$file" "$out"
STUB
chmod +x "$stubs/gh" "$stubs/curl"

# release_bottle TAG CONTENT: a tarball and the JSON that describes it
release_bottle() {
    printf '%s' "$2" > "$rel/attic-0.1.0.$1.bottle.tar.gz"
    hash=$(shasum -a 256 "$rel/attic-0.1.0.$1.bottle.tar.gz" | cut -d' ' -f1)
    bottle_json "$rel/attic-0.1.0.$1.bottle.json" "$1" "$hash"
}
run_collect() { REL="$rel" PATH="$stubs:$PATH" sh "$collect" v0.1.0 "$tmp/collected"; }
fresh_dir() { rm -rf "${tmp:?}/collected"; mkdir "$tmp/collected"; }

release_bottle arm64_tahoe "tahoe bytes"
release_bottle arm64_sequoia "sequoia bytes"
fresh_dir
expect_ok run_collect
if [ "$(wc -l < "$tmp/out" | tr -d ' ')" = 2 ] && grep -q 'sequoia' "$tmp/out" && grep -q 'tahoe' "$tmp/out"; then pass; else fail "both good bottles are kept"; cat "$tmp/out"; fi
# the paths it prints feed render-formula.sh
set --
while read -r f; do set -- "$@" -b "$f"; done < "$tmp/out"
expect_ok sh "$render" "$@" v0.1.0 "$sha"
if grep -qx '  bottle do' "$tmp/out"; then pass; else fail "collected bottles reach the formula"; fi

printf 'tampered' > "$rel/attic-0.1.0.arm64_tahoe.bottle.tar.gz"
fresh_dir
expect_ok run_collect
if [ "$(wc -l < "$tmp/out" | tr -d ' ')" = 1 ] && grep -q 'sequoia' "$tmp/out"; then pass; else fail "a hash mismatch leaves that bottle out"; cat "$tmp/out"; fi
if grep -q 'warning.*arm64_tahoe' "$tmp/err"; then pass; else fail "a hash mismatch is reported"; fi

release_bottle arm64_tahoe "tahoe bytes"
rm "$rel/attic-0.1.0.arm64_sequoia.bottle.tar.gz"
fresh_dir
expect_ok run_collect
if [ "$(wc -l < "$tmp/out" | tr -d ' ')" = 1 ] && grep -q 'tahoe' "$tmp/out"; then pass; else fail "a missing asset leaves that bottle out"; cat "$tmp/out"; fi
if grep -q 'warning.*arm64_sequoia' "$tmp/err"; then pass; else fail "a missing asset is reported"; fi

rm "$rel/attic-0.1.0.arm64_tahoe.bottle.tar.gz" "$rel/attic-0.1.0.arm64_tahoe.bottle.json" "$rel/attic-0.1.0.arm64_sequoia.bottle.json"
fresh_dir
expect_ok run_collect
if [ ! -s "$tmp/out" ]; then pass; else fail "no bottle files, nothing printed"; fi

release_bottle arm64_tahoe "tahoe bytes"
fresh_dir
expect_fail env REL_FAIL=1 REL="$rel" PATH="$stubs:$PATH" sh "$collect" v0.1.0 "$tmp/collected"
expect_fail env REL="$rel" PATH="$stubs:$PATH" sh "$collect" 0.1.0 "$tmp/collected"
expect_fail env REL="$rel" PATH="$stubs:$PATH" sh "$collect" v0.1.0

echo "$passed passed, $failed failed"
[ "$failed" -eq 0 ]
