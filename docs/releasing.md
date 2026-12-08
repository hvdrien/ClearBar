# Releasing

Checklist for maintainers.

## 1. Prepare

1. Bump `version` in `Cargo.toml`, then run `cargo build --release` so `Cargo.lock` follows.
2. In `CHANGELOG.md`, rename *Unreleased* to the new version with today's date, and update the links at the bottom. The release notes are taken from this section.
3. Check locally, with the same Rust as CI (the latest stable: a new Clippy can add lints):
   ```powershell
   rustup update stable
   cargo fmt --check
   cargo clippy --release --all-targets --all-features --locked -- -D warnings
   cargo build --release --locked
   ```
4. Try the build: start, `--quit`, and an Explorer restart.

## 2. Publish

```powershell
git commit -am "ClearBar X.Y.Z"
git tag vX.Y.Z
git push origin main vX.Y.Z
```

The *Release* workflow checks that the tag matches `Cargo.toml`, builds the zip, computes its SHA-256 and publishes the GitHub release with the changelog section as notes.

## 3. After the release

An unsigned program that loads a DLL into Explorer and starts with Windows can trip antivirus heuristics. If Microsoft Defender flags it, submit it as a false positive on the [Microsoft file submission page](https://www.microsoft.com/wdsi/filesubmission), choosing *Software developer*.
