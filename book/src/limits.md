# Limits

- **Matching is testing, not proof.** It shows agreement on the inputs
  tried. Only when every parameter is an Integer with a range, a sized
  type for an Integer or a bool, and there are at most 200,000
  combinations, does `shall` try every valid input and say so.
- **Properties are tested the same way.** They are proved only by listing
  every input, under the same limit. Handing them to a solver is not
  built.
- **Fields need a term with one case.** A dot and `with` are refused
  for a term with several cases, even when every case has the field.
- **Patterns are not checked for gaps or overlap.** Only a pattern that
  looks inside nothing covers its case, and only a pattern after such a
  one is reported as unreachable.
- **No functions as values.** There is no map or filter; working through
  a list means recursing on a position.
- **A spec that searches is slow to check.** The shortest-path example
  takes about six seconds to hold, and that is with the time limit.
- **No shrinking.** Failures are shown shortest first, not reduced to a
  minimal case.
- **Editor positions are by line.** The parser records lines, not
  columns, so a diagnostic underlines its whole line.
- **The server re-reads the whole file on every change.** That is fine
  for files of a few hundred lines.
