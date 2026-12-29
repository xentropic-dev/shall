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
  "where"
  "with"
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
  "."
] @punctuation.delimiter

(primitive_type) @type.builtin
(type_name) @type
(term name: (identifier) @type.definition)

(requirement name: (identifier) @function)
(language) @keyword
"|" @punctuation.delimiter
(case name: (identifier) @constructor)
(case_field name: (identifier) @property)
(field_expression field: (identifier) @property)
(field_value field: (identifier) @property)
(case_pattern case: (identifier) @constructor)
; In a pattern a word with a capital letter is a case, any other a name.
((pattern_name) @constructor
  (#match? @constructor "^[A-Z]"))
((pattern_name) @variable.parameter
  (#not-match? @variable.parameter "^[A-Z]"))
(wildcard) @character.special
((call function: (identifier) @constructor)
  (#match? @constructor "^[A-Z]"))
(definition name: (identifier) @function)
(example requirement: (identifier) @function.call)

((call function: (identifier) @function.builtin)
  (#any-of? @function.builtin
    "floor" "ceil" "trunc" "to_f32" "to_text" "min" "max" "abs" "sqrt" "len"
    "at" "char_at" "slice" "starts_with" "ends_with" "contains" "code" "char"
    "f32_of" "fits_f32" "f32_from_bits" "bits_of" "to_big" "big_of" "to_int"
    "fits_int" "to_f64"))

((call function: (identifier) @function.call)
  (#not-any-of? @function.call
    "floor" "ceil" "trunc" "to_f32" "to_text" "min" "max" "abs" "sqrt" "len"
    "at" "char_at" "slice" "starts_with" "ends_with" "contains" "code" "char"
    "f32_of" "fits_f32" "f32_from_bits" "bits_of" "to_big" "big_of" "to_int"
    "fits_int" "to_f64"))

(parameter name: (identifier) @variable.parameter)
(let_expression name: (identifier) @variable)

(integer) @number
(float) @number.float
(boolean) @boolean
(rejected) @constant.builtin

(string) @string
(escape_sequence) @string.escape
