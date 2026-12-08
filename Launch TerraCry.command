#!/bin/bash
# Double-click this file in Finder to build and open TerraCry.
set -u

project_dir="$(cd -- "$(dirname -- "$0")/landscape-studio" && pwd)" || exit 1

# Finder does not always include rustup's bin directory in its PATH.
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v cargo >/dev/null 2>&1; then
    printf 'Cargo was not found. Install Rust from https://rustup.rs/ and try again.\n'
    if [[ -t 0 ]]; then read -r -p 'Press Return to close this window.'; fi
    exit 1
fi

cd "$project_dir" || exit 1
printf 'Starting TerraCry. The first launch may take a few minutes to build.\n'
if ! cargo run -- "$@"; then
    printf '\nTerraCry could not start. See the error above.\n'
    if [[ -t 0 ]]; then read -r -p 'Press Return to close this window.'; fi
    exit 1
fi
