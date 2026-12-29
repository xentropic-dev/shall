/// Grammar for the contents of a `spec` block in a Shall requirements file.
/// It mirrors the hand-written parser in ../src/parse.rs.

const PREC = {
  implies: 1,
  or: 2,
  and: 3,
  not: 4,
  compare: 5,
  concat: 6,
  add: 7,
  multiply: 8,
  negate: 9,
  call: 10,
  field: 11,
};

const commaSep1 = rule => seq(rule, repeat(seq(',', rule)));
const commaSep = rule => optional(commaSep1(rule));

module.exports = grammar({
  name: 'shall',

  extras: $ => [/\s/, $.comment],

  word: $ => $.identifier,

  conflicts: $ => [[$.with_expression]],

  rules: {
    source_file: $ => repeat($._item),

    _item: $ => choice($.term, $.requirement, $.definition, $.example, $.property),

    // term Force: f32, 0.0..100.0
    // term Yards: real, 0..200, within 0.01
    // term Row: text, 6..6 chars of ".#"
    // term Grid: list of Row, 6..6 items
    term: $ => seq(
      'term',
      field('name', $.identifier),
      ':',
      choice(
        seq(
          field('type', choice($.primitive_type, $.list_type)),
          optional(seq(',', field('range', $.range))),
          optional(seq('of', field('alphabet', $.string))),
          optional(seq(',', field('tolerance', $.tolerance))),
        ),
        field('cases', $.cases),
      ),
    ),

    // term Token: Name(text) | Int(integer)
    // A term that is one of several cases, each carrying its own values.
    cases: $ => seq(optional('|'), $.case, repeat(seq('|', $.case))),

    // A case may name its values, all or none: Reading(fence: Fence, line: integer)
    case: $ => seq(
      field('name', $.identifier),
      optional(seq('(', commaSep1(choice($._type, $.case_field)), ')')),
    ),

    case_field: $ => seq(field('name', $.identifier), ':', field('type', $._type)),

    range: $ => seq(
      field('low', $._bound),
      '..',
      field('high', $._bound),
      optional(choice('chars', 'items')),
    ),

    // How far from the right answer a Real may be: within 0.01, or within 0.1%
    tolerance: $ => seq('within', field('amount', choice($.integer, $.float)), optional('%')),

    _bound: $ => choice($.integer, $.float, $.negative),

    negative: $ => seq('-', choice($.integer, $.float)),

    // requirement slam_distance(force: Force, mass: Mass) -> Tiles = floor(force / mass)
    requirement: $ => seq(
      'requirement',
      field('name', $.identifier),
      field('parameters', $.parameters),
      '->',
      field('result', $._type),
      choice(
        seq('=', field('body', $._expression)),
        // Only in Shall's own requirements: the body is Python in the same file.
        seq('in', field('language', $.language)),
      ),
    ),

    language: _ => 'python',

    // define numerals(n: integer) -> text = ...
    // define digit_at(digits: text, place: natural) -> integer where place < len(digits) = ...
    // Like a requirement, but implementations are not asked to provide it.
    definition: $ => seq(
      'define',
      field('name', $.identifier),
      field('parameters', $.parameters),
      '->',
      field('result', $._type),
      optional(seq('where', field('condition', $._expression))),
      '=',
      field('body', $._expression),
    ),

    parameters: $ => seq('(', commaSep($.parameter), ')'),

    parameter: $ => seq(field('name', $.identifier), ':', field('type', $._type)),

    _type: $ => choice($.primitive_type, $.list_type, $.type_name),

    list_type: $ => seq('list', 'of', field('item', $._type)),

    primitive_type: _ => choice(
      'number', 'integer', 'natural', 'real',
      'i8', 'i16', 'i32', 'i64', 'u8', 'u16', 'u32', 'u64', 'f32', 'f64',
      'text', 'bool',
    ),

    type_name: $ => $.identifier,

    // example greet("world") = "Hello, world!"
    // example greet("") is rejected
    example: $ => seq(
      'example',
      field('requirement', $.identifier),
      field('arguments', $.arguments),
      choice(
        seq('=', field('expected', $._expression)),
        seq('is', field('expected', $.rejected)),
      ),
    ),

    rejected: _ => 'rejected',

    // property for all force: Force, mass: Mass: slam_distance(force, mass) >= 0
    property: $ => seq(
      'property',
      'for',
      'all',
      commaSep1($.parameter),
      ':',
      field('body', $._expression),
    ),

    _expression: $ => choice(
      $.if_expression,
      $.let_expression,
      $.match_expression,
      $.binary_expression,
      $.within_expression,
      $.unary_expression,
      $.with_expression,
      $._primary,
    ),

    // What a dot or the word `with` may follow.
    _primary: $ => choice(
      $.field_expression,
      $.call,
      $.parenthesized,
      $.list,
      $.identifier,
      $.integer,
      $.float,
      $.string,
      $.boolean,
    ),

    // state.line
    field_expression: $ => prec(PREC.field, seq(
      field('value', $._primary),
      '.',
      field('field', $.identifier),
    )),

    // state with line = state.line + 1, fence = Closed
    // It changes the one thing just before it, and each new value reaches
    // as far right as it can.
    // After a comma, a name and an `=` are the next field. Any other comma
    // belongs to whatever the copy sits in, which takes two tokens to tell.
    with_expression: $ => seq(
      field('value', $._primary),
      'with',
      $.field_value,
      repeat(seq(',', $.field_value)),
    ),

    field_value: $ => prec.right(seq(field('field', $.identifier), '=', field('value', $._expression))),

    // `if` and `let` reach as far right as they can.
    if_expression: $ => prec.right(seq(
      'if',
      field('condition', $._expression),
      'then',
      field('consequence', $._expression),
      'else',
      field('alternative', $._expression),
    )),

    // match token | Name(spelling) -> len(spelling) | else -> 0
    match_expression: $ => prec.right(seq(
      'match',
      field('subject', $._expression),
      repeat1($.match_arm),
    )),

    // | Neg(Int(0)) -> ...      | Int(_) | Float(_) -> ...      | else -> ...
    match_arm: $ => prec.right(seq(
      '|',
      choice(
        seq(field('pattern', $._pattern), repeat(seq('|', field('pattern', $._pattern)))),
        'else',
      ),
      '->',
      field('body', $._expression),
    )),

    // A word with a capital letter is a case, any other word a name.
    _pattern: $ => choice(
      $.case_pattern,
      $.wildcard,
      alias($.identifier, $.pattern_name),
      $.integer,
      $.negative,
      $.string,
      $.boolean,
    ),

    case_pattern: $ => seq(field('case', $.identifier), '(', commaSep1($._pattern), ')'),

    wildcard: _ => '_',

    // let total = a + b in ...
    // let Box(side) = shape else 0 in ...
    let_expression: $ => prec.right(seq(
      'let',
      choice(
        field('name', $.identifier),
        field('pattern', $.case_pattern),
      ),
      '=',
      field('value', $._expression),
      optional(seq('else', field('otherwise', $._expression))),
      'in',
      field('body', $._expression),
    )),

    binary_expression: $ => {
      const table = [
        [prec.right, PREC.implies, 'implies'],
        [prec.left, PREC.or, 'or'],
        [prec.left, PREC.and, 'and'],
        [prec.left, PREC.compare, choice('==', '!=', '<', '<=', '>', '>=')],
        [prec.left, PREC.concat, '++'],
        [prec.left, PREC.add, choice('+', '-')],
        [prec.left, PREC.multiply, choice('*', '/', 'div', 'mod', 'quot', 'rem')],
      ];
      return choice(...table.map(([assoc, level, operator]) => assoc(level, seq(
        field('left', $._expression),
        field('operator', operator),
        field('right', $._expression),
      ))));
    },

    // distance within 0.01 of 3.5      share within 0.1% of expected
    within_expression: $ => prec.left(PREC.compare, seq(
      field('left', $._expression),
      field('tolerance', $.tolerance),
      'of',
      field('right', $._expression),
    )),

    unary_expression: $ => choice(
      prec(PREC.not, seq(field('operator', 'not'), field('operand', $._expression))),
      prec(PREC.negate, seq(field('operator', '-'), field('operand', $._expression))),
    ),

    // The name of a type is called like a function: f32(x), text(n).
    call: $ => prec(PREC.call, seq(
      field('function', choice($.identifier, $.primitive_type)),
      field('arguments', $.arguments),
    )),

    arguments: $ => seq('(', commaSep($._expression), ')'),

    parenthesized: $ => seq('(', $._expression, ')'),

    list: $ => seq('[', commaSep($._expression), ']'),

    identifier: _ => /[A-Za-z_][A-Za-z0-9_]*/,

    integer: _ => /\d+/,

    // A dot only belongs to the number when a digit follows, so `1..20` is a range.
    float: _ => /\d+\.\d+/,

    string: $ => seq('"', repeat(choice($.string_content, $.escape_sequence)), '"'),

    string_content: _ => token.immediate(prec(1, /[^"\\\n]+/)),

    escape_sequence: _ => token.immediate(/\\./),

    boolean: _ => choice('true', 'false'),

    comment: _ => token(seq('--', /[^\n]*/)),
  },
});
