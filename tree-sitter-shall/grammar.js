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
};

const commaSep1 = rule => seq(rule, repeat(seq(',', rule)));
const commaSep = rule => optional(commaSep1(rule));

module.exports = grammar({
  name: 'shall',

  extras: $ => [/\s/, $.comment],

  word: $ => $.identifier,

  rules: {
    source_file: $ => repeat($._item),

    _item: $ => choice($.term, $.requirement, $.definition, $.example, $.property),

    // term Force: f32, 0.0..100.0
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
        ),
        field('cases', $.cases),
      ),
    ),

    // term Token: Name(text) | Int(int)
    // A term that is one of several cases, each carrying its own values.
    cases: $ => seq(optional('|'), $.case, repeat(seq('|', $.case))),

    case: $ => seq(
      field('name', $.identifier),
      optional(seq('(', commaSep1($._type), ')')),
    ),

    range: $ => seq(
      field('low', $._bound),
      '..',
      field('high', $._bound),
      optional(choice('chars', 'items')),
    ),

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

    // define numerals(n: int) -> text = ...
    // Like a requirement, but implementations are not asked to provide it.
    definition: $ => seq(
      'define',
      field('name', $.identifier),
      field('parameters', $.parameters),
      '->',
      field('result', $._type),
      '=',
      field('body', $._expression),
    ),

    parameters: $ => seq('(', commaSep($.parameter), ')'),

    parameter: $ => seq(field('name', $.identifier), ':', field('type', $._type)),

    _type: $ => choice($.primitive_type, $.list_type, $.type_name),

    list_type: $ => seq('list', 'of', field('item', $._type)),

    primitive_type: _ => choice('int', 'f32', 'text', 'bool'),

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
      $.unary_expression,
      $.call,
      $.parenthesized,
      $.list,
      $.identifier,
      $.integer,
      $.float,
      $.string,
      $.boolean,
    ),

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

    match_arm: $ => prec.right(seq(
      '|',
      choice(
        seq(field('case', $.identifier), optional(field('names', $.case_names))),
        'else',
      ),
      '->',
      field('body', $._expression),
    )),

    case_names: $ => seq('(', commaSep1($.identifier), ')'),

    let_expression: $ => prec.right(seq(
      'let',
      field('name', $.identifier),
      '=',
      field('value', $._expression),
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
        [prec.left, PREC.multiply, choice('*', '/', '%')],
      ];
      return choice(...table.map(([assoc, level, operator]) => assoc(level, seq(
        field('left', $._expression),
        field('operator', operator),
        field('right', $._expression),
      ))));
    },

    unary_expression: $ => choice(
      prec(PREC.not, seq(field('operator', 'not'), field('operand', $._expression))),
      prec(PREC.negate, seq(field('operator', '-'), field('operand', $._expression))),
    ),

    call: $ => prec(PREC.call, seq(field('function', $.identifier), field('arguments', $.arguments))),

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
