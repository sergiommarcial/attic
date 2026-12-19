# ADR-004: Releases and the Homebrew tap

Status: Accepted (2026-11-24)

## Context

attic is going public. Until now the only Homebrew route was a tap on the
owner's disk that packed a tarball by hand, with paths nobody else has.
Anyone should be able to `brew install` it, every push should be checked,
and shipping a version should take one step that can't publish code CI
hasn't passed.

## Decision

- CI is one reusable workflow, `.github/workflows/checks.yml` (macOS runner,
  the `make ci` prerequisites). `ci.yml` calls it on pushes to `main` and on
  pull requests; `release.yml` calls it before releasing.
- A release starts when the owner pushes a tag `vX.Y.Z`. `scripts/check-tag.sh`
  refuses a tag that isn't exactly `v` plus the workspace version, a tag on a
  commit outside `main` is refused, and the job fails before anything is
  published if `HOMEBREW_TAP_TOKEN` is missing or can't read the tap.
- After the checks pass, the workflow creates the GitHub release, downloads
  GitHub's source tarball for the tag and hashes that download (never a local
  `git archive`, whose bytes differ).
- The formula's source is `packaging/homebrew/attic.rb.in` in this repo.
  `scripts/render-formula.sh` fills in the URL and `sha256`, refusing a hash
  that isn't 64 lowercase hex, and the workflow pushes the result to
  `sergiommarcial/homebrew-attic` as `github-actions[bot]`. The token is
  fine-grained, contents read/write on the tap only.
- Both steps are safe to rerun: an existing release is reused and an
  unchanged formula isn't committed.
- The checks include `scripts/check-formula.sh`: it renders the template
  into a throwaway tap and runs `brew style` and `brew audit --strict`, so a
  broken formula stops the release before users see it.
- Homebrew builds attic from source on the user's Mac. The tap's own CI runs
  a source build, `brew test` and `brew audit --strict` when the formula
  changes. Homebrew requires third-party taps to be trusted, so the install
  instructions start with `brew tap` and `brew trust`.

```mermaid
sequenceDiagram
    participant O as Owner
    participant GA as GitHub Actions
    participant R as GitHub Releases
    participant T as homebrew-attic
    participant B as User's brew
    O->>GA: push tag vX.Y.Z
    GA->>GA: check tag vs Cargo.toml, tag on main, token reads tap
    GA->>GA: checks.yml (make ci on macOS, formula style and audit)
    GA->>R: create release (or reuse it)
    GA->>R: download tag tarball, sha256
    GA->>T: push Formula/attic.rb
    Note over R,B: race: between release and tap push, brew still sees the old version; harmless
    T->>T: tap CI builds, tests, audits
    B->>T: brew update, brew upgrade attic
    B->>R: fetch tarball, build from source
```

```mermaid
stateDiagram-v2
    [*] --> Tagged
    Tagged --> Refused: tag ≠ version, not on main, or bad token
    Tagged --> Checked: checks pass
    Tagged --> Refused: checks fail
    Checked --> Released: release created or reused
    Released --> TapUpdated: formula pushed
    Released --> Released: tap push fails, rerun the workflow
    TapUpdated --> [*]
    Refused --> [*]: fix, delete tag, tag again
```

## Consequences

- Source installs compile attic, which takes a few minutes and pulls in Rust as
  a build dependency. Since the 2026-12-19 update, arm64 Macs on macOS 15 or
  later pour a bottle instead. Nothing is notarized, and bottles are only ad
  hoc signed.
- The formula changes with the code it installs: the `service` block sits in
  the same repo as `launchd.rs`, which it mirrors.
- The tap's `Formula/attic.rb` is generated; a hand edit there is overwritten
  by the next release.
- Users who upgrade can't be un-upgraded, which is why the tag check and the
  CI gate come before the release.
- `make ci` needs `actionlint` and `shellcheck` (`make install-tools`).

## Update 2026-12-19: bottles

Installs compiled attic, which took a few minutes and needed Rust. The release
now also builds a bottle (a prebuilt tarball of the installed files) and the
formula points at it.

- Systems: arm64 on the macOS of two runners, `macos-26` (tag
  `arm64_tahoe`) and `macos-15` (`arm64_sequoia`). Homebrew gives a newer macOS
  the newest older arm64 bottle (`find_older_compatible_tag`), so the first
  serves macOS 26 and later, which includes 27, and the second serves 15. Intel
  and macOS 14 or older build from source as before: the formula keeps its
  `url` and `depends_on "rust" => :build`.
- Where: `.github/workflows/bottle.yml` (reusable, one matrix leg per
  runner). Each leg renders the formula into a throwaway tap, builds with
  `brew install --build-bottle`, writes `brew bottle --json --root-url=<release
  URL>`, installs the result with `brew install ./<file>`, checks it was poured
  from the bottle and that `attic --version` and `attic status` run, and only
  then uploads the tarball and its JSON to the release (`--clobber`, so a rerun
  replaces them). The files are renamed to the JSON's `filename`: `brew bottle`
  writes `attic--0.5.0...` locally, and the URL Homebrew asks for has one dash.
- The formula: `release.yml` calls the bottle workflow after the release
  exists, then a `tap` job downloads each JSON, downloads the asset from the
  public release URL and compares its sha256 with the JSON's, and passes only
  the ones that match to `render-formula.sh -b`. `scripts/bottle-block.sh` turns
  the JSON into the `bottle do` block and refuses a `root_url` that is not this
  tag's release, a filename that is not `attic-<version>.<tag>.bottle.tar.gz`, a
  hash that is not 64 lowercase hex, an odd tag or cellar value (these end up in
  Ruby source), and a repeated tag.
- Failure: a leg that fails builds no bottle and the formula goes out
  without it (`tap` runs after `!cancelled()`), so that system compiles; the
  run is still red so the owner sees it. A bottle that does not install never
  reaches the release, so never the formula. A hash mismatch between asset and
  JSON leaves that bottle out with a warning.
- Checks before a tag: `make check-formula` audits the formula with and
  without a bottle block. `bottle-check.yml` runs the same build on the two
  runners against the latest release's source, without uploading, when a pull
  request touches the bottle files or by hand (Actions, "Run workflow"). That
  proves the steps on real runners before a tag depends on them.
- Cost: two macOS arm64 legs per release (Rust from a bottle, then the
  release build). The first dry run took 1m49s on `macos-15` and 2m33s on
  `macos-26`. The same two legs run on a pull request that touches those
  files. Standard arm64 macOS runners are free for public repositories. No new third-party action: the workflow uses `gh`, `jq`, `curl`
  and `brew`, so no new commit pin.
- Trust: the bottle is built by this repository's workflow from the tag's
  source and served from the same release as the source tarball. A reader of the
  formula trusts the tap token (it writes the formula that holds the hashes) and
  who can write release assets. A bottle is ad hoc signed by Homebrew; it is not
  notarized, and it does not keep Full Disk Access across an upgrade (that
  needs the signed binary, Task 5b).

## Update 2026-12-19, later: what the first real run found

The v0.5.1 release built and installed both bottles, then failed at the upload:
`gh release upload` ran from a temporary folder that is not a clone, and `gh`
could not tell which repository it was in. The tap job did what it was built
for: it ran anyway, and the formula went out without bottles, so installs kept
compiling. A rerun of the failed legs cannot repair that, because a rerun uses
the workflow file at the tag.

Changes: every job that calls `gh` sets `GH_REPO`; a preflight step reads the
release before the build starts, so a missing release or token fails in
seconds, not after the build; and the tap job's "keep only the bottles whose
asset has the JSON's hash" logic moved from inline shell into
`scripts/collect-bottles.sh`, tested in `scripts/test-release-scripts.sh` against
stand-ins for `gh` and `curl` (a tampered asset, a missing one, no bottles, a
failing `gh`). The upload and the tap job with real bottles are exercised by the
next tag.

```mermaid
sequenceDiagram
    participant O as Owner
    participant GA as release.yml
    participant R as GitHub Releases
    participant B as bottle.yml, one leg per runner
    participant T as homebrew-attic
    participant U as User's brew
    O->>GA: push tag vX.Y.Z
    GA->>R: create release, hash the source tarball
    GA->>B: call with the tag, upload on
    B->>B: build, brew bottle --json, install from the file, run attic
    B->>R: upload the tarball and its JSON (after the install check)
    GA->>R: download each JSON and its asset, compare sha256
    GA->>T: push the formula, bottle block for the matches only
    Note over R,T: race: a formula without bottles stays valid; the same tag rerun replaces assets and the formula
    U->>T: brew upgrade attic
    U->>R: bottle for this macOS, or the source tarball when none matches
```

```mermaid
stateDiagram-v2
    [*] --> Released: release created
    Released --> Building: bottle leg starts
    Building --> NoBottle: build or install check fails
    Building --> Uploaded: tarball and JSON on the release
    Uploaded --> Verified: asset sha256 equals the JSON's
    Uploaded --> NoBottle: download fails or hash differs
    Verified --> InFormula: bottle block written
    NoBottle --> InFormula: that system builds from source
    InFormula --> [*]
```

## Alternatives considered

- Prebuilt bottles with `brew test-bot`: fast installs, more CI to keep
  working. Done in the 2026-12-19 update below, but with `brew bottle` in our
  own workflow, not `test-bot` (it targets a tap's own pull request flow).
- homebrew-core: needs an existing user base first.
- `brew bump-formula-pr`: opens a pull request per release that the owner
  then merges by hand. One more step for a one-person tap.
- Formula kept by hand in the tap, CI editing `url` and `sha256`: the tap
  would need a formula pointing at a release that doesn't exist yet, and the
  `service` block would drift from `launchd.rs`.

## Diagrams

*Update, 2026-12-19.* Two diagrams for the bottle flow, in the update above.
*Direction, 2026-12-11.* No other diagram changes.

## Domain documents

*Direction, 2026-12-11.* No change from [ADR-007](ADR-007-domain-contexts.md): releases touch no context.

- [Glossary](../glossary.md)
- [Context map](../diagrams/contexts/overview.md)
