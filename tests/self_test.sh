#!/bin/sh
# Checks Shall against its own requirements in docs/reqs. Those are written
# in Python for now, so this needs a build with the bootstrap feature, and
# python3.
set -e
cd "$(dirname "$0")/.."

cargo build --release --features bootstrap --quiet
shall=./target/release/shall

# The input generator is random, so there is no one right answer to match.
# Its promises are tested instead: generated values satisfy their terms.
cargo test --release --features bootstrap --quiet

for spec in docs/reqs/*.req.md; do
    $shall hold "$spec"
    echo
    # Ten times the usual number of inputs. A mistake in one operator shows
    # up in a handful of generated trees in ten thousand, which is too few
    # to count on.
    $shall match "$spec" --cases 100000 -- $shall self
done

# Leave the ordinary build in place for whatever runs next.
cargo build --release --quiet
