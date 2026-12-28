"""Drives `shall lsp` over stdin/stdout and checks its answers.

    python3 tests/lsp_test.py
"""

import json
import pathlib
import subprocess
import sys

root = pathlib.Path(__file__).resolve().parent.parent
spec = (root / "tests/fixtures/slam.req.md").read_text()
uri = "file:///slam.req.md"
server = subprocess.Popen([root / "target/release/shall", "lsp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
next_id = 0


def send(method, params, request=True):
    global next_id
    msg = {"jsonrpc": "2.0", "method": method, "params": params}
    if request:
        next_id += 1
        msg["id"] = next_id
    body = json.dumps(msg).encode()
    server.stdin.write(b"Content-Length: %d\r\n\r\n%s" % (len(body), body))
    server.stdin.flush()


def read():
    length = 0
    while (header := server.stdout.readline().strip()):
        if header.lower().startswith(b"content-length:"):
            length = int(header.split(b":")[1])
    return json.loads(server.stdout.read(length))


def ask(method, params):
    send(method, params)
    return read()["result"]


def change(text):
    """Replace the document and return the diagnostics the server publishes."""
    send("textDocument/didChange", {"textDocument": {"uri": uri}, "contentChanges": [{"text": text}]}, request=False)
    return read()["params"]["diagnostics"]


def position(needle, text=spec):
    """The position just inside the first occurrence of `needle`."""
    for row, line in enumerate(text.splitlines()):
        if needle in line:
            return {"line": row, "character": line.index(needle) + 1}
    raise AssertionError(needle)


def at(needle):
    return {"textDocument": {"uri": uri}, "position": position(needle)}


failures = 0


def check(name, ok, detail=""):
    global failures
    failures += not ok
    print(("  ok    " if ok else "  FAIL  ") + name + (f"  {detail}" if not ok else ""))


caps = ask("initialize", {"capabilities": {}})["capabilities"]
check("initialize advertises hover", caps.get("hoverProvider") is True, caps)

send("textDocument/didOpen", {"textDocument": {"uri": uri, "text": spec}}, request=False)
diags = read()["params"]["diagnostics"]
check("the example spec has no diagnostics", diags == [], diags)

hover = ask("textDocument/hover", at("Force` of the slam"))
check("hover on a term in prose shows its range", "term Force: f32, 0.0..100.0" in hover["contents"]["value"], hover)

hover = ask("textDocument/hover", at("slam_distance(force, mass) <= gap then"))
check("hover on a requirement shows its signature",
      "requirement slam_distance(force: Force, mass: Mass) -> Tiles" in hover["contents"]["value"], hover)
check("hover counts the examples", "5 examples" in hover["contents"]["value"], hover)

hover = ask("textDocument/hover", at("floor(force / mass)"))
check("hover on a built-in explains it", "floor(x: f32) -> int" in hover["contents"]["value"], hover)

where = ask("textDocument/definition", at("Mass) -> Tiles"))
line = spec.splitlines()[where["range"]["start"]["line"]]
check("definition of a term goes to its declaration", line.startswith("term Mass:"), where)
start, end = where["range"]["start"]["character"], where["range"]["end"]["character"]
check("definition selects just the name", line[start:end] == "Mass", line[start:end])

labels = {i["label"] for i in ask("textDocument/completion", at("floor(force / mass)"))}
check("completion in a spec block offers terms, requirements, keywords and built-ins",
      {"Force", "slam_distance", "requirement", "floor"} <= labels, labels)
labels = {i["label"] for i in ask("textDocument/completion", at("knocks the target"))}
check("completion in plain prose offers nothing", labels == set(), labels)
labels = {i["label"] for i in ask("textDocument/completion", at("Force` of the slam"))}
check("completion inside backticks offers names only", "Force" in labels and "requirement" not in labels, labels)

outline = [s["name"] for s in ask("textDocument/documentSymbol", {"textDocument": {"uri": uri}})]
check("the outline lists terms, requirements and properties in order",
      outline[:5] == ["Force", "Mass", "Tiles", "Name", "slam_distance"] and outline.count("property") == 3, outline)

diags = change(spec.replace("| 10.0      | 3.0      | 3        |", "| 10.0      | 3.0      | 4        |"))
check("a wrong example is reported on its row",
      len(diags) == 1 and "the example says 4, the requirement gives 3" in diags[0]["message"], diags)

diags = change(spec.replace("/ 4.0)", "/ 4)"))
check("a type error is reported", len(diags) == 1 and "cannot combine f32 and int" in diags[0]["message"], diags)

labels = {i["label"] for i in ask("textDocument/completion", at("floor(force / mass)"))}
check("names are still offered while the file has an error", "Force" in labels, labels)

diags = change(spec.replace("`Force` of the slam", "`Power` of the slam"))
check("a stale name in prose is reported", len(diags) == 1 and "`Power`" in diags[0]["message"], diags)

diags = change(spec.replace("<= 25", "<= 24"))
check("a false property is reported with a counterexample",
      len(diags) == 1 and "this property fails for force=" in diags[0]["message"], diags)

diags = change(spec.replace("- [x] Does a slam", "- [ ] Does a slam"))
check("an open question is reported as information",
      len(diags) == 1 and diags[0]["severity"] == 3, diags)

diags = change(spec.replace("-> Tiles\n  = floor(force / mass)", "-> Tiles\n  = floor(force / mass) + 1"))
check("a result outside its declared range is reported",
      any("outside its declared result" in d["message"] for d in diags), diags)

# The newer parts of the language: lists, recursion and definitions.
for name in ["fizzbuzz", "leap_year", "fibonacci", "roman", "shortest_path"]:
    diags = change((root / f"examples/{name}.req.md").read_text())
    check(f"the {name} example has no diagnostics", diags == [], diags)

grid_spec = (root / "examples/shortest_path.req.md").read_text()
hover = ask("textDocument/hover", {"textDocument": {"uri": uri}, "position": position("within(grid, start_x", grid_spec)})
check("hover on a definition says define, with its list type",
      "define within(grid: Grid, x: int" in hover["contents"]["value"], hover)
hover = ask("textDocument/hover", {"textDocument": {"uri": uri}, "position": position("Grid,", grid_spec)})
check("hover on a list term shows its item type and count",
      "term Grid: list of Row, 6..6 items" in hover["contents"]["value"], hover)
hover = ask("textDocument/hover", {"textDocument": {"uri": uri}, "position": position("Row,", grid_spec)})
check("hover on a text term shows its allowed characters",
      'term Row: text, 6..6 chars of ".#"' in hover["contents"]["value"], hover)

# Terms with cases and match.
cases_spec = (root / "tests/fixtures/cases.req.md").read_text()
diags = change(cases_spec)
check("the cases fixture has no diagnostics", diags == [], diags)
hover = ask("textDocument/hover", {"textDocument": {"uri": uri}, "position": position("Negate(inner)", cases_spec)})
check("hover on a case shows its term",
      "term Expr: Number(Small) | Add(Expr, Expr) | Negate(Expr) | Sum(list of Expr)" in hover["contents"]["value"], hover)
diags = change(cases_spec.replace("      | Negate(inner) -> 0 - value(inner)\n", ""))
check("a match that misses a case is reported",
      any("no branch for Negate" in d["message"] for d in diags), diags)

diags = change("# Notes\n\nJust prose, no spec blocks.\n")
check("a Markdown file with no spec is left alone", diags == [], diags)

check("shutdown is acknowledged", ask("shutdown", None) is None)
send("exit", None, request=False)
check("the server exits cleanly", server.wait(timeout=5) == 0)

print("\nall passed" if not failures else f"\n{failures} failed")
sys.exit(1 if failures else 0)
