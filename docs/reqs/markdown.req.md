# Markdown

A requirements file is Markdown, and some of its Markdown means
something to Shall. This file says what Shall reads out of a page: which
lines are spec, which are Python, where the sections are, which tables
give examples, which questions are open, and which names the prose
mentions. The reader in the tool is matched against it.

The requirements are written in Python, for the reason given in the
tokenizer's file.

## A page as lines

Shall cannot invent text that happens to contain a code fence or a
heading, so a page is given as a list of lines, each one of a few kinds.

```spec
term Word:  text, 1..3 chars of "a_1"
term Level: int, 1..3

term Marker: Ticks | LongTicks | Tildes
term Tag:    Spec | Python | Other | Bare

term Title: Plain(Word) | Examples(Word) | ExamplesTicked(Word)

term Line:
  | Fence(Marker, Tag)
  | Heading(Level, Title)
  | Prose(Word)
  | Mention(Word)
  | Open(Word)
  | Done(Word)
  | Row(Word, Word)
  | Rule
  | Indented(Word)
  | Blank

term Page: list of Line, 0..12 items

requirement line_text(line: Line) -> text in python
```

A `Word` is sometimes a name and sometimes not: one starting with a
digit is not. `line_text` gives the text of a line, so that what each
kind looks like is part of these requirements and not a private matter
of whoever implements them.

```python
def kind(v):
    return next(iter(v))


def parts(v):
    return v[kind(v)]


MARKER = {"Ticks": "```", "LongTicks": "````", "Tildes": "~~~"}
INFO = {"Spec": "spec", "Python": "python", "Other": "text", "Bare": ""}


def line_text(line):
    k, p = kind(line), parts(line)
    if k == "Fence":
        return MARKER[kind(p[0])] + INFO[kind(p[1])]
    if k == "Heading":
        word = parts(p[1])[0]
        title = {"Plain": word, "Examples": "Examples: " + word,
                 "ExamplesTicked": "Examples: `" + word + "`"}[kind(p[1])]
        return "#" * p[0] + " " + title
    if k == "Prose":
        return p[0]
    if k == "Mention":
        return "see `" + p[0] + "` here"
    if k == "Open":
        return "- [ ] " + p[0]
    if k == "Done":
        return "- [x] " + p[0]
    if k == "Row":
        return "| " + p[0] + " | " + p[1] + " |"
    if k == "Rule":
        return "|---|---|"
    if k == "Indented":
        return "  " + p[0]
    return ""
```

```spec
example line_text(Fence(Ticks, Spec)) = "```spec"
example line_text(Fence(LongTicks, Bare)) = "````"
example line_text(Fence(Tildes, Other)) = "~~~text"
example line_text(Heading(2, ExamplesTicked("a_1"))) = "## Examples: `a_1`"
example line_text(Mention("a")) = "see `a` here"
example line_text(Open("a")) = "- [ ] a"
example line_text(Row("a", "1")) = "| a | 1 |"
example line_text(Indented("a")) = "  a"
example line_text(Blank) = ""
```

## What is read

```spec
term Span:     Block(int, int)
term Section:  Under(int, text)
term TableRow: Cells(int, list of text)
term Table:    ExamplesFor(text, int, list of text, list of TableRow)
term Question: Asked(int, text)
term Naming:   Mentioned(int, text)

term Reading:
  | Read(list of text, list of text, list of Span, list of Section, list of Table, list of Question, list of Naming)
  | NeverClosed(int)

requirement reading(page: Page) -> Reading in python
```

Lines are numbered from 1. A reading holds, in order:

1. The spec: one text per line of the page, the line itself where it is
   inside a spec block and empty everywhere else, so that a spec line
   keeps its line number.
2. The Python, in the same form.
3. Each spec block, as the lines of its opening and closing fences.
4. Each heading, as its line and the path of headings down to it, joined
   with " › ".
5. Each examples table.
6. Each open question, as its line and its words.
7. Each name mentioned in prose, as its line and the name.

The rules:

- **Fences.** A line starting with three or more backticks, or three or
  more tildes, opens a code block. The first word after them says what
  the block holds; only "spec" and "python" mean anything. The block is
  closed by a line of the same character, at least as many of them, and
  nothing else. A block that is never closed makes the whole page
  unreadable, and the reading is the line that opened it.
- **Inside a block** nothing else is looked for: no headings, questions,
  tables or mentions.
- **Headings.** One to six `#` and a space. A heading ends every earlier
  heading at its level or deeper. Backticks are dropped from the path.
- **Examples tables.** A heading that starts "Examples:" names a
  requirement, with or without backticks around the name. Until the next
  heading, each run of lines starting with `|` is a table for it: the
  first line is the header, a line of dashes straight after the header
  is skipped, and the rest are rows. Any other line, or a fence, ends
  the table.
- **Open questions.** A line starting `- [ ]`, with `*` or `+` allowed
  in place of the dash. A ticked box is not a question.
- **Mentions.** A name between single backticks. Text between backticks
  that is not a name, such as one starting with a digit, is not a
  mention.

```python
def is_name(s):
    return (s != "" and (s[0] == "_" or s[0].isascii() and s[0].isalpha())
            and all(c == "_" or c.isascii() and c.isalnum() for c in s))


def cells(row):
    row = row.strip()
    if row.startswith("|"):
        row = row[1:]
    if row.endswith("|"):
        row = row[:-1]
    return [c.strip() for c in row.split("|")]


def is_rule(row):
    return all(c != "" and set(c) <= set("-:") for c in row)


def mentions_in(line, number, found):
    i = 0
    while i < len(line):
        if line[i] != "`":
            i += 1
            continue
        run = len(line[i:]) - len(line[i:].lstrip("`"))
        start = i + run
        # The span ends at the next run of exactly as many backticks.
        j, end = start, None
        while j < len(line) and end is None:
            if line[j] != "`":
                j += 1
                continue
            closing = len(line[j:]) - len(line[j:].lstrip("`"))
            if closing == run:
                end = j
            j += closing
        if end is None:
            return
        if run == 1 and is_name(line[start:end]):
            found.append({"Mentioned": [number, line[start:end]]})
        i = end + run


def reading(page):
    spec, python, blocks, sections, tables, questions, mentions = [], [], [], [], [], [], []
    fence, path, examples_for, table = None, [], None, None

    def end_table():
        nonlocal table
        if table is not None:
            tables.append({"ExamplesFor": table})
            table = None

    for number, line in enumerate(map(line_text, page), 1):
        t = line.lstrip()
        if fence is not None:
            marker, length, holds, opened = fence
            run = len(t) - len(t.lstrip(marker))
            closes = run >= length and t[run:].strip() == ""
            if closes:
                if holds == "spec":
                    blocks.append({"Block": [opened, number]})
                fence = None
            spec.append(line if holds == "spec" and not closes else "")
            python.append(line if holds == "python" and not closes else "")
            continue
        spec.append("")
        python.append("")

        if t.startswith("```") or t.startswith("~~~"):
            length = len(t) - len(t.lstrip(t[0]))
            info = t[length:].split()
            holds = info[0] if info and info[0] in ("spec", "python") else ""
            fence = (t[0], length, holds, number)
            end_table()
            continue

        hashes = len(t) - len(t.lstrip("#"))
        if 1 <= hashes <= 6 and t[hashes:].startswith(" "):
            title = t[hashes:].strip().rstrip("#").strip()
            while path and path[-1][0] >= hashes:
                path.pop()
            examples_for = None
            if title.lower().startswith("examples:"):
                examples_for = title[len("examples:"):].strip().strip("`")
            path.append((hashes, title.replace("`", "")))
            sections.append({"Under": [number, " › ".join(name for _, name in path)]})

        for bullet in ("- [ ] ", "* [ ] ", "+ [ ] "):
            if t.startswith(bullet):
                questions.append({"Asked": [number, t[len(bullet):].strip()]})

        if examples_for is not None and t.startswith("|"):
            row = cells(t)
            if table is None:
                table = [examples_for, number, row, []]
            elif not (is_rule(row) and table[3] == []):
                table[3].append({"Cells": [number, row]})
        else:
            end_table()

        mentions_in(line, number, mentions)

    if fence is not None:
        return {"NeverClosed": [fence[3]]}
    end_table()
    return {"Read": [spec, python, blocks, sections, tables, questions, mentions]}
```

```spec
example reading([]) = Read([], [], [], [], [], [], [])

example reading([Fence(Ticks, Spec), Indented("a"), Fence(Ticks, Bare), Prose("a")])
  = Read(["", "  a", "", ""], ["", "", "", ""], [Block(1, 3)], [], [], [], [])

example reading([Fence(Ticks, Python), Prose("a"), Fence(Ticks, Bare)])
  = Read(["", "", ""], ["", "a", ""], [], [], [], [], [])

example reading([Fence(LongTicks, Spec), Fence(Ticks, Bare), Fence(LongTicks, Bare)])
  = Read(["", "```", ""], ["", "", ""], [Block(1, 3)], [], [], [], [])

example reading([Fence(Ticks, Spec), Fence(Tildes, Bare), Fence(Ticks, Bare)])
  = Read(["", "~~~", ""], ["", "", ""], [Block(1, 3)], [], [], [], [])

example reading([Prose("a"), Fence(Ticks, Other), Open("a")]) = NeverClosed(2)

example reading([Fence(Ticks, Bare), Open("a"), Heading(1, Plain("a")), Mention("a"), Fence(Ticks, Bare)])
  = Read(["", "", "", "", ""], ["", "", "", "", ""], [], [], [], [], [])

example reading([Heading(1, Plain("a")), Heading(2, Plain("_")), Heading(2, Plain("a1")), Heading(1, Plain("_"))])
  = Read(["", "", "", ""], ["", "", "", ""], [],
         [Under(1, "a"), Under(2, "a › _"), Under(3, "a › a1"), Under(4, "_")], [], [], [])

example reading([Open("a"), Done("a"), Mention("a"), Mention("1a")])
  = Read(["", "", "", ""], ["", "", "", ""], [], [], [], [Asked(1, "a")], [Mentioned(3, "a")])

example reading([Heading(2, ExamplesTicked("a")), Row("a", "_"), Rule, Row("1", "11"), Prose("a"), Row("a", "a")])
  = Read(["", "", "", "", "", ""], ["", "", "", "", "", ""], [],
         [Under(1, "Examples: a")],
         [ExamplesFor("a", 2, ["a", "_"], [Cells(4, ["1", "11"])]), ExamplesFor("a", 6, ["a", "a"], [])],
         [], [Mentioned(1, "a")])

example reading([Row("a", "a"), Heading(1, Examples("a")), Heading(1, Plain("a")), Row("a", "a")])
  = Read(["", "", "", ""], ["", "", "", ""], [], [Under(2, "Examples: a"), Under(3, "a")], [], [], [])
```

## Not checked

- Lines of kinds other than those in `Line`: indented fences, headings
  with closing hashes, tables with other than two columns, questions
  written with `*` or `+`, and code spans of two or more backticks.
- That prose only mentions names the spec defines. That needs the spec
  as well as the page.
- What the examples in a table mean. Reading the cells as values is the
  parser's job.

## Open questions

- [x] How can a page be generated? As a list of lines of known kinds, with the text of each kind fixed by a requirement.
- [x] What does a page with an unclosed block read as? Nothing but the line that opened the block.
- [x] Do headings, questions and mentions inside a code block count? No.
- [x] Is a ticked box a question? No.
