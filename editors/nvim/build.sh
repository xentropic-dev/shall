#!/bin/sh
# Builds what the Neovim plugin needs: the shall binary (for the language
# server) and the tree-sitter parser.
set -e
cd "$(dirname "$0")/../.."

# Extra arguments go to cargo. When working on Shall itself, pass
# `--features bootstrap` so the language server accepts docs/reqs.
cargo build --release --quiet "$@"
mkdir -p editors/nvim/parser
tree-sitter build --output editors/nvim/parser/shall.so tree-sitter-shall
echo "built target/release/shall and editors/nvim/parser/shall.so"
