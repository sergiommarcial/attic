#!/bin/sh
# Tests check-tag.sh, bottle-block.sh and render-formula.sh. Run: sh scripts/test-release-scripts.sh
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

echo "$passed passed, $failed failed"
[ "$failed" -eq 0 ]
