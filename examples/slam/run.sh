#!/bin/sh
# Builds everything and matches each implementation against the Slam spec.
set -e
cd "$(dirname "$0")/../.."

cargo build --release --workspace --quiet
(cd examples/slam/go && go build -o slam-go .)

shall=./target/release/shall
spec=examples/slam/slam.req.md

$shall hold "$spec"
echo
echo "--- Rust ---"
$shall match "$spec" -- ./target/release/slam-rust
echo
echo "--- Python ---"
$shall match "$spec" -- python3 examples/slam/python/adapter.py
echo
echo "--- Go ---"
$shall match "$spec" -- examples/slam/go/slam-go
echo
echo "--- Python with ordinary 64-bit floats: expected to fail ---"
$shall match "$spec" -- python3 examples/slam/python/adapter.py slam_float64 || true
