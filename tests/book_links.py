#!/usr/bin/env python3
"""Checks the links inside the built documentation.

    tests/book_links.py [DIRECTORY] [PREFIX]

Reads every HTML file under DIRECTORY (book/book unless given) and checks
that each link to another file of the site names a file that is there, and
that each link to a place in a page names an id that page has. PREFIX
(/shall/ unless given) is the path the site is served under. Links to other
sites are not followed.
"""

import sys
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit

root = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).parent.parent / "book/book").resolve()
prefix = sys.argv[2] if len(sys.argv) > 2 else "/shall/"


class Page(HTMLParser):
    """The ids a page has, the links it makes, and its <base>, if any."""

    def __init__(self):
        super().__init__()
        self.ids, self.links, self.base = set(), [], None

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if attrs.get("id"):
            self.ids.add(attrs["id"])
        if tag == "a" and attrs.get("name"):
            self.ids.add(attrs["name"])
        if tag == "base":
            self.base = attrs.get("href")
        elif attrs.get("href") is not None:
            self.links.append(attrs["href"])
        if attrs.get("src") is not None:
            self.links.append(attrs["src"])


pages = {}
for file in sorted(root.rglob("*.html")):
    page = Page()
    page.feed(file.read_text(encoding="utf-8"))
    pages[file] = page

if not pages:
    sys.exit(f"{root}: no HTML files; build the book first")

broken = []
count = 0
for file, page in pages.items():
    here = file.relative_to(root)
    for link in page.links:
        url = urlsplit(link)
        if url.scheme or url.netloc:
            continue
        count += 1
        path = unquote(url.path)
        if not path:
            # A place in this page.
            target = file
        elif path.startswith("/"):
            if not path.startswith(prefix):
                broken.append(f"{here}: {link} is outside {prefix}")
                continue
            target = root / path[len(prefix):]
        elif page.base:
            # The 404 page is served at any address, so its links are taken
            # from the top of the site.
            if page.base != prefix:
                broken.append(f"{here}: <base> is {page.base}, not {prefix}")
                continue
            target = root / path
        else:
            target = file.parent / path
        target = target.resolve()
        if target.is_dir():
            target = target / "index.html"
        if root not in target.parents or not target.is_file():
            broken.append(f"{here}: {link} names a file that is not there")
            continue
        fragment = unquote(url.fragment)
        if fragment and target in pages and fragment not in pages[target].ids:
            broken.append(f"{here}: {link} names a place that is not in the page")

for line in broken:
    print(line, file=sys.stderr)
if broken:
    sys.exit(f"{len(broken)} broken links in {root}")
print(f"{count} links in {len(pages)} pages, none broken.")
