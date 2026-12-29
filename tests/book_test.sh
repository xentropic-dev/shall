#!/bin/sh
# Checks the documentation in book/ with Shall itself: every page that holds
# a spec must hold, and so must every requirements file a page shows.
#
# The pages are checked as they are written in book/src, not as mdBook
# builds them. That is the same thing, because a page with a spec block may
# not use an mdBook directive such as {{#include}}, which is checked here.
# So what Shall reads is what the reader of the site is shown, and this
# script needs no mdBook.
set -e
cd "$(dirname "$0")/.."

cargo build --release --quiet
shall=./target/release/shall

root=$(pwd -P)
list=$(mktemp)
trap 'rm -f "$list" "$list.sorted"' EXIT

# Pages with a spec block of their own.
find book/src -name '*.md' | sort | while read -r page; do
    if grep -Eq '^[[:space:]]*(```+|~~~+)[[:space:]]*spec([[:space:]]|$)' "$page"; then
        if grep -q '{{#' "$page"; then
            echo "$page: a page with a spec block may not use an mdBook directive" >&2
            exit 1
        fi
        echo "$page"
    fi
done > "$list"

# Requirements files that a page shows with {{#include}}. A path is taken
# from the directory of the page, as mdBook takes it.
grep -ro '{{#include [^}:]*\.req\.md' book/src | sort | while IFS=: read -r page directive; do
    target=$(dirname "$page")/${directive#"{{#include "}
    if [ ! -s "$target" ]; then
        echo "$page: includes $target, which is missing or empty" >&2
        exit 1
    fi
    target=$(cd "$(dirname "$target")" && pwd -P)/$(basename "$target")
    echo "${target#"$root/"}"
done >> "$list"

sort -u "$list" > "$list.sorted"
checked=0
while read -r spec; do
    echo "=================================================================="
    # A file with no spec block does not hold, so nothing passes by being empty.
    $shall hold "$spec"
    checked=$((checked + 1))
done < "$list.sorted"

echo "=================================================================="
# The implementation that "A first spec" walks through must match its spec.
$shall match book/src/first-spec/ticket.req.md -- python3 book/src/first-spec/ticket.py

echo "=================================================================="
if [ "$checked" -eq 0 ]; then
    echo "no page was checked" >&2
    exit 1
fi
echo "$checked pages and requirements files hold."
