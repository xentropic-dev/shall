// Syntax highlighting for Shall.
//
// mdBook highlights code with the highlight.js it ships, which does not know
// Shall. This file registers the language with that highlighter and then
// highlights the blocks tagged `spec`, `shall` or `requirements`, which
// mdBook's own pass left plain. It uses only class names that all of mdBook's themes colour.
//
// The words follow tree-sitter-shall/grammar.js and queries/highlights.scm.
(function () {
  'use strict';
  if (typeof hljs === 'undefined') {
    return;
  }

  var KEYWORDS =
    'term requirement define example property for all match let in where ' +
    'with is list of chars items if then else and or not implies ' +
    'div mod quot rem within';

  var TYPES =
    'number integer natural real i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 ' +
    'text bool';

  var BUILT_INS = [
    'floor', 'ceil', 'trunc', 'round', 'min', 'max', 'abs', 'sqrt', 'len',
    'at', 'char_at', 'slice', 'starts_with', 'ends_with', 'contains', 'code',
    'char', 'bits', 'f32_from_bits', 'f64_from_bits',
  ];

  hljs.registerLanguage('shall', function (hljs) {
    return {
      name: 'Shall',
      aliases: ['spec'],
      keywords: {
        keyword: KEYWORDS,
        built_in: TYPES,
        literal: 'true false rejected',
      },
      contains: [
        hljs.COMMENT('--', '$'),
        { className: 'string', begin: '"', end: '"', contains: [hljs.BACKSLASH_ESCAPE] },
        // `1..20` is two numbers: a point belongs to a number only when a
        // digit follows it.
        { className: 'number', begin: /\b\d+(\.\d+)?/ },
        // A built-in function, where it is called.
        { className: 'title', begin: '\\b(' + BUILT_INS.join('|') + ')(?=\\()' },
        // A word that starts with a capital letter is a term or a case.
        { className: 'variable', begin: /\b[A-Z][A-Za-z0-9_]*/ },
      ],
    };
  });

  // A whole requirements file, shown as its Markdown source: the headings,
  // the fences, and Shall inside each `spec` block.
  hljs.registerLanguage('requirements', function () {
    return {
      name: 'Shall requirements file',
      contains: [
        { className: 'section', begin: /^#{1,6} .*$/ },
        {
          className: 'comment',
          begin: /^```spec$/,
          starts: { end: /^```$/, returnEnd: true, subLanguage: 'shall' },
        },
        { className: 'comment', begin: /^```.*$/ },
      ],
    };
  });

  var blocks = document.querySelectorAll(
    'code.language-spec, code.language-shall, code.language-requirements'
  );
  Array.prototype.forEach.call(blocks, function (block) {
    hljs.highlightBlock(block);
  });
})();
