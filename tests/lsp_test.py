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
check("hover on a built-in explains it", "floor(x: number) -> integer" in hover["contents"]["value"], hover)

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

diags = change(spec.replace("else floor((force - f32(gap) * mass) / 4.0)", "else (force - f32(gap) * mass) / 4.0"))
check("a type error is reported",
      len(diags) == 1 and "declared to give integer but its body gives f32" in diags[0]["message"], diags)

diags = change(spec.replace("/ 4.0)", "/ 4)"))
check("a written number takes on the type it meets", diags == [], diags)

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
hover = ask("textDocument/hover", {"textDocument": {"uri": uri}, "position": position("fewest(grid, start_x", grid_spec)})
check("hover on a definition says define, with its list type",
      "define fewest(grid: Grid, x: integer" in hover["contents"]["value"], hover)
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

# Named fields, conditions, patterns and slices.
reader_spec = (root / "tests/fixtures/reader.req.md").read_text()
diags = change(reader_spec)
check("the reader fixture has no diagnostics", diags == [], diags)


def reader_hover(needle):
    return ask("textDocument/hover", {"textDocument": {"uri": uri}, "position": position(needle, reader_spec)})


hover = reader_hover("Reader) -> Reader")
check("hover on a term shows its field names",
      "term Reader: Reading(words: Words, line: Place, done: bool)" in hover["contents"]["value"], hover)
hover = reader_hover("slice(word, 0")
check("hover on slice explains it", "slice(x, from: integer, to: integer)" in hover["contents"]["value"], hover)
hover = reader_hover("where r.line")
check("hover on where explains it", "where CONDITION" in hover["contents"]["value"], hover)
hover = reader_hover("with line = r.line + 1")
check("hover on with explains it", "VALUE with FIELD = NEW" in hover["contents"]["value"], hover)
labels = {i["label"] for i in ask("textDocument/completion",
                                  {"textDocument": {"uri": uri}, "position": position("slice(word, 0", reader_spec)})}
check("completion offers the newer words", {"where", "with", "match", "slice", "Reader", "advance"} <= labels, labels)

diags = change(reader_spec.replace("r.line < 3 implies advance(r).line", "advance(r).line"))
check("a call that breaks a condition is reported",
      len(diags) == 1 and "which breaks its condition" in diags[0]["message"], diags)
diags = change(reader_spec.replace("where r.line < 3\n", "where r.line > 3\n"))
check("a condition that no input meets is reported",
      any("the condition of `advance`, so nothing was checked" in d["message"] for d in diags), diags)
diags = change(reader_spec.replace("where r.line < 3\n", "where 6 / r.line > 1\n"))
check("a condition that cannot be worked out is reported",
      any("its condition cannot be worked out: division by zero" in d["message"] for d in diags), diags)
diags = change(reader_spec.replace("where r.line < 3\n", ""))
check("without its condition the definition has inputs with no answer",
      any("has no answer" in d["message"] and "outside its declared result" in d["message"] for d in diags), diags)
diags = change(reader_spec.replace("r with done = true, line", "r with done = true, lines"))
check("a field that is not there is reported",
      len(diags) == 1 and "`Reading` has no field `lines`; its fields are words, line, done" in diags[0]["message"], diags)
diags = change(reader_spec.replace("      | else                -> false\n", ""))
check("a match that only looks inside a case is reported",
      len(diags) == 1 and "no branch for Skip, Both" in diags[0]["message"]
      and "does not cover its case" in diags[0]["message"], diags)
diags = change(reader_spec.replace("let Skip(n) = step else 0 in n", "let Skip(n) = step in n"))
check("a let that can fail without an else is reported",
      len(diags) == 1 and "does not fit every value" in diags[0]["message"], diags)

# Integers of any size, sized types, tolerances and the bits of an f32.
numbers_spec = (root / "tests/fixtures/numbers.req.md").read_text()
diags = change(numbers_spec)
check("the numbers fixture has no diagnostics", diags == [], diags)


def numbers_hover(needle):
    return ask("textDocument/hover", {"textDocument": {"uri": uri}, "position": position(needle, numbers_spec)})


hover = numbers_hover("Dozen, b: Dozen")
check("hover on an Integer term shows its range", "term Dozen: integer, 0..12" in hover["contents"]["value"], hover)
hover = numbers_hover("Share) -> Share")
check("hover on an f64 term shows its range", "term Share: f64, 0.0..1.0" in hover["contents"]["value"], hover)
hover = numbers_hover("Length: real")
check("hover on a term with a tolerance shows it", "term Length: real, 0.0..200.0, within 0.01" in hover["contents"]["value"], hover)
hover = numbers_hover("integer, 0..12")
check("hover on integer explains the type", "Integer of any size" in hover["contents"]["value"], hover)
hover = numbers_hover("f64, 0.0..1.0")
check("hover on f64 explains the type", "double precision" in hover["contents"]["value"], hover)
hover = numbers_hover("u8, 0..127")
check("hover on a sized type explains it", "must still fit" in hover["contents"]["value"], hover)
hover = numbers_hover("div among")
check("hover on div explains it", "rounds down" in hover["contents"]["value"], hover)
hover = numbers_hover("within 0.001 of")
check("hover on within explains it", "within" in hover["contents"]["value"] and "of" in hover["contents"]["value"], hover)
hover = numbers_hover("f32((f64(a)")
check("hover on f32 shows both forms",
      "f32(x: number) -> f32" in hover["contents"]["value"] and "f32(t: text) -> f32" in hover["contents"]["value"], hover)
hover = numbers_hover("f32_from_bits(bits(x) + 1)")
check("hover on f32_from_bits explains it", "f32_from_bits(n: integer) -> f32" in hover["contents"]["value"], hover)
labels = {i["label"] for i in ask("textDocument/completion",
                                  {"textDocument": {"uri": uri}, "position": position("a * 12 + b", numbers_spec)})}
check("completion offers the number types, the words and the conversions",
      {"number", "integer", "natural", "real", "i8", "u64", "f32", "f64", "div", "mod", "quot", "rem", "within",
       "round", "text", "bits", "f32_from_bits", "f64_from_bits", "Dozen"} <= labels, labels)
check("completion no longer offers the old names",
      not ({"int", "big", "to_big", "big_of", "to_int", "fits_int", "to_f64", "to_f32", "to_text", "bits_of"} & labels), labels)
diags = change(numbers_spec.replace("= n div among", "= n / among"))
check("a quotient that is not whole is not an Integer",
      len(diags) >= 1 and all("is a Real, where an Integer is needed" in d["message"] for d in diags), diags)
diags = change(numbers_spec.replace("diagonal(side) within 0.001 of side * 1.4142135", "diagonal(side) == side * 1.4142135"))
check("a Real compared for equality is reported",
      len(diags) == 1 and "==" in diags[0]["message"] and "within" in diags[0]["message"], diags)
diags = change(numbers_spec.replace("example rest(0.25) = 0.75", "example rest(0.25) = 0.5"))
check("a wrong f64 example is reported",
      len(diags) == 1 and "the example says 0.5, the requirement gives 0.75" in diags[0]["message"], diags)
diags = change(numbers_spec.replace("example diagonal(1) = 1.41", "example diagonal(1) = 1.43"))
check("an example outside the tolerance is reported",
      len(diags) == 1 and "the example says 1.43" in diags[0]["message"], diags)
diags = change(numbers_spec.replace("term Length: real, 0..200, within 0.01", "term Length: real, 0..200"))
check("an example on a Real with no tolerance cannot pass",
      len(diags) == 1 and "cannot pass" in diags[0]["message"], diags)

diags = change("# Notes\n\nJust prose, no spec blocks.\n")
check("a Markdown file with no spec is left alone", diags == [], diags)

check("shutdown is acknowledged", ask("shutdown", None) is None)
send("exit", None, request=False)
check("the server exits cleanly", server.wait(timeout=5) == 0)

print("\nall passed" if not failures else f"\n{failures} failed")
sys.exit(1 if failures else 0)
