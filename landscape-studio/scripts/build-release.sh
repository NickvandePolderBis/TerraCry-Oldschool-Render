#!/bin/sh
# Build a release executable on macOS or Linux and collect its editable assets.
# Usage: ./scripts/build-release.sh [rust-target-triple]
# An optional target requires its Rust standard library, SDK and linker already
# installed. Run natively on each platform unless cross tools are configured.
set -eu
project_dir=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$project_dir"
target=${1:-$(rustc -vV | sed -n 's/^host: //p')}
case "$target" in *-windows-*) exe=terracry.exe ;; *) exe=terracry ;; esac
cargo build --release --locked --target "$target"
output="dist/$target"
mkdir -p "$output/landscape" "$output/materials"
cp "target/$target/release/$exe" "$output/$exe"
cp landscape/*.template.terra "$output/landscape/"
cp landscape/*.template.png "$output/landscape/"
cp materials/*.template.mat "$output/materials/"
printf 'Release folder: %s/%s\n' "$project_dir" "$output"
