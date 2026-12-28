#!/bin/sh
# Builds everything, checks each example spec, and matches the Rust, Python
# and Go implementations against it.
set -e
cd "$(dirname "$0")/.."

cargo build --release --workspace --quiet
(cd examples/go && go build -o examples-go .)

shall=./target/release/shall

for spec in examples/*.req.md; do
    echo "=================================================================="
    $shall hold "$spec"
    for implementation in "./target/release/examples-rust" "python3 examples/python/adapter.py" "examples/go/examples-go"; do
        echo
        # Unquoted on purpose: the Python command is two words.
        $shall match "$spec" -- $implementation
    done
done

echo "=================================================================="
echo "Fibonacci by Binet's formula in floating point: expected to fail"
echo
$shall match examples/fibonacci.req.md -- python3 examples/python/adapter.py fibonacci_binet || true
