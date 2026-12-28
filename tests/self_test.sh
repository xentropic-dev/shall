#!/bin/sh
# Checks Shall against its own requirements in docs/reqs. Those are written
# in Python for now, so this needs a build with the bootstrap feature, and
# python3.
set -e
cd "$(dirname "$0")/.."

cargo build --release --features bootstrap --quiet
shall=./target/release/shall

for spec in docs/reqs/*.req.md; do
    $shall hold "$spec"
    echo
    $shall match "$spec" -- $shall self
done

# Leave the ordinary build in place for whatever runs next.
cargo build --release --quiet
