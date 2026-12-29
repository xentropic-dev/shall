#!/bin/sh
# Installs the mdBook this book is built with into a directory:
#
#     book/install-mdbook.sh DIRECTORY
#
# The version is pinned in this file and nowhere else. The archive comes from
# mdBook's releases on GitHub and is checked against the SHA-256 that
# GitHub publishes for it. Only Linux on x86-64 is covered, which is what
# the workflows run on; anywhere else,
#
#     cargo install mdbook --version 0.5.4 --locked
set -eu

version=0.5.4
archive=mdbook-v$version-x86_64-unknown-linux-musl.tar.gz
sha256=5222beabd3e37dc5be0d18ff99b79058469354db5c220153a1b92db5ba12be89

into=${1:?usage: install-mdbook.sh DIRECTORY}
mkdir -p "$into"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

curl -fsSL -o "$work/$archive" "https://github.com/rust-lang/mdBook/releases/download/v$version/$archive"
echo "$sha256  $work/$archive" | sha256sum --check --quiet
tar -xzf "$work/$archive" -C "$into" mdbook
"$into/mdbook" --version
