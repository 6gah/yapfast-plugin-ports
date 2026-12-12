#!/usr/bin/env bash
# Starts a port: scripts/new.sh <name> "<one-line description>"
set -euo pipefail
cd "$(dirname "$0")/.."
name=$1; description=$2
mkdir -p "plugins/$name/src"
cat > "plugins/$name/Cargo.toml" <<TOML
[package]
name = "$name"
version = "1.0.0"
description = "$description"
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish.workspace = true

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
yapfast-pdk.workspace = true
kit.workspace = true
TOML
