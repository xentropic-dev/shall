# Markdown

A requirements file is Markdown, and some of its Markdown means
something to Shall. This file says what Shall reads out of a page: which
lines are spec, which are Python, where the sections are, which tables
give examples, which questions are open, and which names the prose
mentions. The reader in the tool is matched against it.

Both requirements here, `line_text` and `reading`, are written in Shall.

## A page as lines

Shall cannot invent text that happens to contain a code fence or a
heading, so a page is given as a list of lines, each one of a few kinds.

```spec
term Word:  text, 1..3 chars of "a_1"
term Level: integer, 1..3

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
```

A `Word` is sometimes a name and sometimes not: one starting with a
digit is not. `line_text` gives the text of a line, so that what each
kind looks like is part of these requirements and not a private matter
of whoever implements them.

```spec
define marker_text(marker: Marker) -> text
  = match marker
      | Ticks     -> "```"
      | LongTicks -> "````"
      | Tildes    -> "~~~"

define info_word(tag: Tag) -> text
  = match tag
      | Spec   -> "spec"
      | Python -> "python"
      | Other  -> "text"
      | Bare   -> ""

define title_text(title: Title) -> text
  = match title
      | Plain(word)          -> word
      | Examples(word)       -> "Examples: " ++ word
      | ExamplesTicked(word) -> "Examples: `" ++ word ++ "`"

define hashes(level: Level) -> text
  = if level == 1 then "#" else "#" ++ hashes(level - 1)

requirement line_text(line: Line) -> text
  = match line
      | Fence(marker, tag)    -> marker_text(marker) ++ info_word(tag)
      | Heading(level, title) -> hashes(level) ++ " " ++ title_text(title)
      | Prose(word)           -> word
      | Mention(word)         -> "see `" ++ word ++ "` here"
      | Open(word)            -> "- [ ] " ++ word
      | Done(word)            -> "- [x] " ++ word
      | Row(left, right)      -> "| " ++ left ++ " | " ++ right ++ " |"
      | Rule                  -> "|---|---|"
      | Indented(word)        -> "  " ++ word
      | Blank                 -> ""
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
term Span:     Block(integer, integer)
term Section:  Under(integer, text)
term TableRow: Cells(integer, list of text)
term Table:    ExamplesFor(text, integer, list of text, list of TableRow)
term Question: Asked(integer, text)
term Naming:   Mentioned(integer, text)

term Reading:
  | Read(list of text, list of text, list of Span, list of Section, list of Table, list of Question, list of Naming)
  | NeverClosed(integer)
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

## Text

The rules are about the text of a line, so they need a few ways of
taking text apart. `after` is a text without its first few characters.
`leading` and `trailing` count how many times one character is repeated
at the start of a text and at its end.

```spec
define after(s: text, n: integer) -> text
  where 0 <= n and n <= len(s)
  = slice(s, n, len(s))

define leading(s: text, c: text) -> integer
  where len(c) == 1
  = if starts_with(s, c) then 1 + leading(after(s, 1), c) else 0

define trailing(s: text, c: text) -> integer
  where len(c) == 1
  = if ends_with(s, c) then 1 + trailing(slice(s, 0, len(s) - 1), c) else 0

define without_leading(s: text, c: text) -> text
  where len(c) == 1
  = after(s, leading(s, c))

define without_trailing(s: text, c: text) -> text
  where len(c) == 1
  = slice(s, 0, len(s) - trailing(s, c))

define stripped(s: text, c: text) -> text
  where len(c) == 1
  = without_trailing(without_leading(s, c), c)
```

Space around a piece of text never counts. Here a space is the space
character and nothing else: no line that a `Line` stands for holds a
tab.

```spec
define trimmed(s: text) -> text
  = stripped(s, " ")
```

`before` counts the characters in front of the first place a character
appears, and gives the whole length when it appears nowhere.
`first_word` is what stands before the first space, once the spaces in
front are gone. `without` leaves a character out everywhere.

```spec
define before(s: text, c: text) -> integer
  where len(c) == 1
  = if s == "" or starts_with(s, c) then 0
    else 1 + before(after(s, 1), c)

define first_word(s: text) -> text
  = let word = without_leading(s, " ") in
    slice(word, 0, before(word, " "))

define without(s: text, c: text) -> text
  where len(c) == 1
  = if s == "" then ""
    else if starts_with(s, c) then without(after(s, 1), c)
    else slice(s, 0, 1) ++ without(after(s, 1), c)
```

`lower` turns the capital letters A to Z into small ones and leaves
every other character alone.

```spec
define lower(s: text) -> text
  = if s == "" then ""
    else let c = code(slice(s, 0, 1)) in
         let small = if code("A") <= c and c <= code("Z") then c + 32 else c in
         char(small) ++ lower(after(s, 1))

example after("abc", 1) = "bc"
example leading("##  a", "#") = 2
example trailing("a", "#") = 0
example stripped("`a_1`", "`") = "a_1"
example trimmed("  a  b ") = "a  b"
example before("a | 1", "|") = 2
example before("a", "|") = 1
example first_word("  spec  a") = "spec"
example first_word("") = ""
example without("a`1`", "`") = "a1"
example lower("Examples: A_1") = "examples: a_1"
```

## From line to line

A page is read one line at a time, from the top. What a line means
depends on what came before it, so the reader carries a `Progress` from
each line to the next. It holds the seven parts of the reading as far as
they have got, and four things more:

- the code block the line is in, if it is in one: the character of the
  fence that opened it, how many of them there were, the first word
  after them and the line it was on;
- the headings the line is under, outermost first, each with its level;
- the requirement named by the examples heading in force, if there is
  one;
- the examples table being read, if there is one.

```spec
term FenceMark: text, 1..1 chars of "`~"

term Fencing: Outside | Within(mark: FenceMark, length: integer, word: text, opened: integer)
term Above:   HeadingAbove(level: integer, name: text)
term InForce: NoExamples | ExamplesOf(text)
term Pending: NoTable | Begun(Table)

term Progress: SoFar(
  spec_lines:   list of text,
  python_lines: list of text,
  blocks:       list of Span,
  sections:     list of Section,
  tables:       list of Table,
  questions:    list of Question,
  mentions:     list of Naming,
  fence:        Fencing,
  path:         list of Above,
  examples:     InForce,
  table:        Pending)

define start() -> Progress
  = SoFar([], [], [], [], [], [], [], Outside, [], NoExamples, NoTable)
```

Each rule below takes the progress so far, the number of a line and its
text, and gives the progress after that line. Where a rule ignores the
spaces a line starts with, it is given the text without them.

## The rules

### Fences

A line starting with three or more backticks, or three or more tildes,
opens a code block. The first word after them says what the block holds;
only "spec" and "python" mean anything. The block is closed by a line of
the same character, at least as many of them, and nothing else. A fence
ends any table being read.

```spec
term Opening: NotAFence | Opens(mark: FenceMark, length: integer, word: text)

define fence_of(t: text, mark: FenceMark) -> Opening
  = let length = leading(t, mark) in
    if length >= 3 then Opens(mark, length, first_word(after(t, length)))
    else NotAFence

define opening(t: text) -> Opening
  = if starts_with(t, "~") then fence_of(t, "~") else fence_of(t, "`")

define open_block(so_far: Progress, line_number: integer, t: text) -> Progress
  = let Opens(mark, length, word) = opening(t) else so_far in
    end_table(so_far) with fence = Within(mark, length, word, line_number)

define closes_block(t: text, mark: FenceMark, length: integer) -> bool
  = let run = leading(t, mark) in
    run >= length and trimmed(after(t, run)) == ""

example opening("~~~~ spec a") = Opens("~", 4, "spec")
example opening("```") = Opens("`", 3, "")
example opening("``") = NotAFence
example opening("a ```") = NotAFence
example closes_block("````  ", "`", 3) = true
example closes_block("```", "`", 4) = false
example closes_block("~~~", "`", 3) = false
example closes_block("```spec", "`", 3) = false
```

A block that is never closed makes the whole page unreadable, and the
reading is the line that opened it. That is said by `reading` itself,
at the end.

### Inside a block

Inside a block nothing else is looked for: no headings, questions,
tables or mentions. A line inside a spec block is a line of the spec,
and a line inside a Python block is a line of the Python. The fences
themselves are neither. Closing a spec block adds it to the blocks.

```spec
define in_block(so_far: Progress, line_number: integer, line: text) -> Progress
  where so_far.fence != Outside
  = let Within(mark, length, word, opened) = so_far.fence else so_far in
    let closed = closes_block(without_leading(line, " "), mark, length) in
    so_far with
      spec_lines   = so_far.spec_lines ++ [if word == "spec" and not closed then line else ""],
      python_lines = so_far.python_lines ++ [if word == "python" and not closed then line else ""],
      blocks       = if word == "spec" and closed then so_far.blocks ++ [Block(opened, line_number)]
                     else so_far.blocks,
      fence        = if closed then Outside else so_far.fence
```

A line outside every block is no line of the spec and none of the
Python.

```spec
define not_code(so_far: Progress) -> Progress
  = so_far with
      spec_lines   = so_far.spec_lines ++ [""],
      python_lines = so_far.python_lines ++ [""]
```

### Headings

One to six `#` and a space. The title is what follows, without any `#`
at its end. A heading ends every earlier heading at its level or deeper.
Backticks are dropped from the path.

```spec
define is_heading(t: text) -> bool
  = let level = leading(t, "#") in
    1 <= level and level <= 6 and starts_with(after(t, level), " ")

define heading_title(t: text) -> text
  = trimmed(without_trailing(trimmed(without_leading(t, "#")), "#"))

define still_open(path: list of Above, level: integer) -> list of Above
  = if path == [] then []
    else if at(path, len(path) - 1).level >= level
      then still_open(slice(path, 0, len(path) - 1), level)
    else path

define joined(path: list of Above) -> text
  = if path == [] then ""
    else if len(path) == 1 then at(path, 0).name
    else joined(slice(path, 0, len(path) - 1)) ++ " › " ++ at(path, len(path) - 1).name

define heading(so_far: Progress, line_number: integer, t: text) -> Progress
  = if not is_heading(t) then so_far
    else
      let level = leading(t, "#") in
      let title = heading_title(t) in
      let path = still_open(so_far.path, level) ++ [HeadingAbove(level, without(title, "`"))] in
      so_far with
        path     = path,
        examples = examples_named(title),
        sections = so_far.sections ++ [Under(line_number, joined(path))]

example is_heading("## a") = true
example is_heading("##a") = false
example is_heading("####### a") = false
example heading_title("##  a `b` ##") = "a `b`"
example still_open([HeadingAbove(1, "a"), HeadingAbove(2, "b"), HeadingAbove(3, "c")], 2) = [HeadingAbove(1, "a")]
example joined([HeadingAbove(1, "a"), HeadingAbove(3, "c")]) = "a › c"
```

### Examples tables

A heading that starts "Examples:", in capital or small letters, names a
requirement, with or without backticks around the name. Any other
heading names none.

```spec
define examples_named(title: text) -> InForce
  = if starts_with(lower(title), "examples:")
    then ExamplesOf(stripped(trimmed(after(title, len("examples:"))), "`"))
    else NoExamples

example examples_named("Examples: `a_1`") = ExamplesOf("a_1")
example examples_named("EXAMPLES:a") = ExamplesOf("a")
example examples_named("More examples: a") = NoExamples
```

Until the next heading, each run of lines starting with `|` is a table
for it: the first line is the header, a line of dashes straight after
the header is skipped, and the rest are rows. The cells of a line are
what stands between its bars, without the space around each. A line of
dashes is one whose every cell is made of `-` and `:` and is not empty.

```spec
define cells(row: text) -> list of text
  = let whole = trimmed(row) in
    let opened = if starts_with(whole, "|") then after(whole, 1) else whole in
    split_at_bars(if ends_with(opened, "|") then slice(opened, 0, len(opened) - 1) else opened)

define split_at_bars(s: text) -> list of text
  = let n = before(s, "|") in
    if n == len(s) then [trimmed(s)]
    else [trimmed(slice(s, 0, n))] ++ split_at_bars(after(s, n + 1))

define only_dashes(cell: text) -> bool
  = cell == "" or (contains("-:", slice(cell, 0, 1)) and only_dashes(after(cell, 1)))

define is_rule(row: list of text) -> bool
  = row == [] or (at(row, 0) != "" and only_dashes(at(row, 0)) and is_rule(slice(row, 1, len(row))))

define with_row(table: Table, line_number: integer, row: list of text) -> Table
  = let ExamplesFor(name, line, header, rows) = table in
    if is_rule(row) and rows == [] then table
    else ExamplesFor(name, line, header, rows ++ [Cells(line_number, row)])

example cells("| a | 1 |") = ["a", "1"]
example cells("a|| 1 ") = ["a", "", "1"]
example cells("|") = [""]
example is_rule(["---", ":-:"]) = true
example is_rule(["---", ""]) = false
example is_rule(["a", "---"]) = false
```

Any other line, or a fence, ends the table. So does the end of the
page.

```spec
define end_table(so_far: Progress) -> Progress
  = match so_far.table
      | NoTable      -> so_far
      | Begun(table) -> so_far with tables = so_far.tables ++ [table], table = NoTable

define table_line(so_far: Progress, line_number: integer, t: text) -> Progress
  = let ExamplesOf(name) = so_far.examples else end_table(so_far) in
    if not starts_with(t, "|") then end_table(so_far)
    else match so_far.table
      | NoTable      -> so_far with table = Begun(ExamplesFor(name, line_number, cells(t), []))
      | Begun(table) -> so_far with table = Begun(with_row(table, line_number, cells(t)))
```

### Open questions

A line starting `- [ ]`, with `*` or `+` allowed in place of the dash,
and a space after the box. A ticked box is not a question.

```spec
define is_question(t: text) -> bool
  = starts_with(t, "- [ ] ") or starts_with(t, "* [ ] ") or starts_with(t, "+ [ ] ")

define question(so_far: Progress, line_number: integer, t: text) -> Progress
  = if not is_question(t) then so_far
    else so_far with questions = so_far.questions ++ [Asked(line_number, trimmed(after(t, len("- [ ] "))))]

example is_question("* [ ] a") = true
example is_question("- [x] a") = false
example is_question("- [ ]") = false
```

### Mentions

A name between single backticks. A name is made of the letters A to Z
and a to z, the digits and `_`, and does not start with a digit. Text
between backticks that is not a name, such as one starting with a digit,
is not a mention.

```spec
define is_letter(c: text) -> bool
  where len(c) == 1
  = c == "_" or (code("a") <= code(c) and code(c) <= code("z"))
             or (code("A") <= code(c) and code(c) <= code("Z"))

define is_digit(c: text) -> bool
  where len(c) == 1
  = code("0") <= code(c) and code(c) <= code("9")

define name_characters(s: text) -> bool
  = s == "" or ((is_letter(slice(s, 0, 1)) or is_digit(slice(s, 0, 1))) and name_characters(after(s, 1)))

define is_name(s: text) -> bool
  = s != "" and is_letter(slice(s, 0, 1)) and name_characters(s)

example is_name("a_1") = true
example is_name("_") = true
example is_name("1a") = false
example is_name("a b") = false
example is_name("") = false
```

Backticks come in runs. A run opens a span of text, and the span ends at
the next run of exactly as many backticks; a longer or shorter run on
the way is part of the span. Only a span between runs of one backtick
can be a mention. After a span the search goes on behind the run that
closed it, and a run that nothing closes ends the search for that line.

```spec
term SpanEnd: EndsAt(integer) | NeverEnds

define span_end(line: text, run: integer, from: integer) -> SpanEnd
  where 0 <= from and from <= len(line)
  = if from == len(line) then NeverEnds
    else let here = leading(after(line, from), "`") in
      if here == 0 then span_end(line, run, from + 1)
      else if here == run then EndsAt(from)
      else span_end(line, run, from + here)

define mentions_from(line: text, line_number: integer, from: integer) -> list of Naming
  where 0 <= from and from <= len(line)
  = if from == len(line) then []
    else let run = leading(after(line, from), "`") in
      if run == 0 then mentions_from(line, line_number, from + 1)
      else
        let EndsAt(end) = span_end(line, run, from + run) else [] in
        let span = slice(line, from + run, end) in
        (if run == 1 and is_name(span) then [Mentioned(line_number, span)] else [])
          ++ mentions_from(line, line_number, end + run)

define mentioned(so_far: Progress, line_number: integer, line: text) -> Progress
  = so_far with mentions = so_far.mentions ++ mentions_from(line, line_number, 0)

example span_end("a `b` c", 1, 3) = EndsAt(4)
example span_end("a ``b` c``", 2, 4) = EndsAt(8)
example span_end("a `b", 1, 3) = NeverEnds
example mentions_from("see `a` and `1a` and `b_2`", 7, 0) = [Mentioned(7, "a"), Mentioned(7, "b_2")]
example mentions_from("``a`` `b` `c", 1, 0) = [Mentioned(1, "b")]
example mentions_from("`a``b`", 1, 0) = []
```

## The whole page

A line inside a block is read by that rule alone. A line that opens a
block does nothing else. Every other line is tried against the
remaining rules in turn: a line can be a heading and mention a name as
well.

```spec
define after_line(so_far: Progress, line_number: integer, line: text) -> Progress
  = let t = without_leading(line, " ") in
    if so_far.fence != Outside then in_block(so_far, line_number, line)
    else if opening(t) != NotAFence then open_block(not_code(so_far), line_number, t)
    else
      let headed = heading(not_code(so_far), line_number, t) in
      let asked = question(headed, line_number, t) in
      let tabled = table_line(asked, line_number, t) in
      mentioned(tabled, line_number, line)
```

`after_lines` is the progress after the first lines of a page, and
`reading` is what has been read after the last one.

```spec
define after_lines(page: Page, count: integer) -> Progress
  where 0 <= count and count <= len(page)
  = if count == 0 then start()
    else after_line(after_lines(page, count - 1), count, line_text(at(page, count - 1)))

requirement reading(page: Page) -> Reading
  = let last = end_table(after_lines(page, len(page))) in
    match last.fence
      | Within(_, _, _, opened) -> NeverClosed(opened)
      | Outside ->
          Read(last.spec_lines, last.python_lines, last.blocks, last.sections,
               last.tables, last.questions, last.mentions)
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
