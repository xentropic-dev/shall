; Highlights for Shall spec blocks. No two patterns capture the same node, so
; the result is the same in editors where the first match wins and in those
; where the last one does.

(comment) @comment

[
  "term"
  "requirement"
  "define"
  "match"
  "example"
  "property"
  "for"
  "all"
  "let"
  "in"
  "is"
  "list"
  "of"
  "chars"
  "items"
] @keyword

[
  "if"
  "then"
  "else"
] @keyword.conditional

[
  "and"
  "or"
  "not"
  "implies"
] @keyword.operator

[
  "+"
  "-"
  "*"
  "/"
  "%"
  "++"
  "=="
  "!="
  "<"
  "<="
  ">"
  ">="
  "="
  "->"
  ".."
] @operator

[
  "("
  ")"
  "["
  "]"
] @punctuation.bracket

[
  ","
  ":"
] @punctuation.delimiter

(primitive_type) @type.builtin
(type_name) @type
(term name: (identifier) @type.definition)

(requirement name: (identifier) @function)
(language) @keyword
"|" @punctuation.delimiter
(case name: (identifier) @constructor)
(match_arm case: (identifier) @constructor)
(case_names (identifier) @variable.parameter)
((call function: (identifier) @constructor)
  (#match? @constructor "^[A-Z]"))
(definition name: (identifier) @function)
(example requirement: (identifier) @function.call)

((call function: (identifier) @function.builtin)
  (#any-of? @function.builtin
    "floor" "ceil" "trunc" "to_f32" "to_text" "min" "max" "abs" "sqrt" "len"
    "at" "char_at" "starts_with" "ends_with" "contains"))

((call function: (identifier) @function.call)
  (#not-any-of? @function.call
    "floor" "ceil" "trunc" "to_f32" "to_text" "min" "max" "abs" "sqrt" "len"
    "at" "char_at" "starts_with" "ends_with" "contains"))

(parameter name: (identifier) @variable.parameter)
(let_expression name: (identifier) @variable)

(integer) @number
(float) @number.float
(boolean) @boolean
(rejected) @constant.builtin

(string) @string
(escape_sequence) @string.escape
