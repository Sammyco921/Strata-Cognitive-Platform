# Strata Kernel v1.0 — Release Artifacts

This directory contains release artifacts for the Strata Kernel v1.0.

## Files

- `checksums.txt` — SHA-256 checksums of all source files (generated at tag time)

## Verification

To verify source integrity after checkout:

```sh
sha256sum --check release/checksums.txt
```

## Build

From the repository root:

```sh
cargo build --release
cargo test
```
