#!/usr/bin/env bash
# Runs the steps of CI's Rust and Release build jobs with the Rust they use: RUST_VERSION in
# .github/workflows/ci.yml, in the official rust image. The local toolchain may be another one, and a
# newer clippy finds what an older one doesn't. `scripts/rust-like-ci.sh 1.101.0` tries another version,
# as before raising RUST_VERSION.
#
# Downloads and builds are kept in ~/.cache/laravel-rust-devtools-ci/<version>, owned by you; delete the
# folder to free the space.
set -euo pipefail

root=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
workflow="$root/.github/workflows/ci.yml"
version=${1:-$(sed -n "s/^ *RUST_VERSION: *'\{0,1\}\([0-9.]*\)'\{0,1\}$/\1/p" "$workflow")}
if [ -z "$version" ]; then
    echo "RUST_VERSION not found in $workflow" >&2
    exit 1
fi
image="laravel-rust-devtools-ci:$version"
cache="${XDG_CACHE_HOME:-$HOME/.cache}/laravel-rust-devtools-ci/$version"
mkdir -p "$cache/cargo" "$cache/target"

printf 'FROM rust:%s\nRUN rustup component add rustfmt clippy\n' "$version" |
    docker build -q -t "$image" - >/dev/null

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
