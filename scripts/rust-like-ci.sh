#!/usr/bin/env bash
# Runs the steps of CI's Rust and Release build jobs with the Rust they use: .github/rust-version, in Docker. The local
# toolchain may be another one, and a newer clippy finds what an older one doesn't. `scripts/rust-like-ci.sh 1.102.0`
# tries another version, as before raising .github/rust-version. The Rust comes from rustup on the image rust:1, and the
# image with it is kept: Docker Hub may get the image of a release only days after it.
#
# Downloads and builds are kept in ~/.cache/laravel-rust-devtools-ci/<version>, owned by you; delete the
# folder to free the space.
set -euo pipefail

root=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
version=${1:-$(cat "$root/.github/rust-version")}
image="laravel-rust-devtools-ci:$version"
cache="${XDG_CACHE_HOME:-$HOME/.cache}/laravel-rust-devtools-ci/$version"
mkdir -p "$cache/cargo" "$cache/target"

printf 'FROM rust:1\nRUN rustup toolchain install %s --profile minimal -c rustfmt,clippy && rustup default %s\n' \
    "$version" "$version" | docker build -q -t "$image" - >/dev/null

# As yourself, so nothing in the repository or the cache belongs to root.
docker run --rm --user "$(id -u):$(id -g)" \
    -v "$root:/work" -w /work \
    -v "$cache/cargo:/cache/cargo" -v "$cache/target:/cache/target" \
    -e CARGO_HOME=/cache/cargo -e CARGO_TARGET_DIR=/cache/target -e CARGO_BUILD_BUILD_DIR=/cache/target \
    -e HOME=/tmp -e CARGO_TERM_COLOR=always -e CARGO_INCREMENTAL=0 \
    "$image" bash -euo pipefail -c '
        step() { echo "== $*"; "$@"; }
        rustc --version
        step cargo fmt --all --check
        step cargo clippy --workspace --all-targets --locked -- -D warnings
        step cargo test --workspace --locked
        RUSTDOCFLAGS="-D warnings" step cargo doc -p laravel-rust-devtools --no-deps --locked
        step cargo package -p laravel-rust-devtools --locked
        step cargo clippy --workspace --all-targets --locked --release -- -D warnings
        step cargo test --workspace --locked --release
    '
