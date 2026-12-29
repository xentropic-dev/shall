#!/bin/sh
# Builds the documentation in book/ and checks what was built.
#
# mdBook has no way to treat a warning as an error: it reports a broken
# {{#include}} and carries on. So its log is read here, and any warning or
# error fails. Then the links between the built pages are checked.
#
# Uses the mdbook on the PATH, or the one named by MDBOOK. It must be the
# version that book/install-mdbook.sh pins.
set -e
cd "$(dirname "$0")/.."

mdbook=${MDBOOK:-mdbook}
want=$(sed -n 's/^version=//p' book/install-mdbook.sh)
have=$("$mdbook" --version)
if [ "$have" != "mdbook v$want" ]; then
    echo "the book is built with mdbook v$want, and this is $have" >&2
    exit 1
fi

log=$(mktemp)
trap 'rm -f "$log"' EXIT
status=0
"$mdbook" build book > "$log" 2>&1 || status=$?
cat "$log"
if [ "$status" -ne 0 ]; then
    exit "$status"
fi
if grep -Eq '^[[:space:]]*(WARN|ERROR)' "$log"; then
    echo "mdBook reported a warning or an error" >&2
    exit 1
fi

python3 tests/book_links.py book/book
