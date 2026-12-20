// Rattle's grammar for tree-sitter.
//
// It follows rattle/compiler/syntax/specs/Grammar.antt (and Tokens.antt for the lexical rules).
// Node names follow tree-sitter-rust where Rattle has the same construct, so that queries and
// tools written for Rust carry over. The text in a clause's braces is AnTT: it is one
// `antt_text` node, which `queries/injections.scm` hands to AnTT's grammar.

/// <reference types="tree-sitter-cli/dsl" />
// @ts-check

// From the loosest to the tightest, as in Operators.antt. Only assignments group to the right.
const PREC = {
  closure: -1,
  assign: 1,
  range: 2,
  or: 3,
  and: 4,
  comparative: 5,
  bitor: 6,
  bitxor: 7,
  bitand: 8,
  shift: 9,
  additive: 10,
  multiplicative: 11,
  cast: 12,
  unary: 13,
  try: 14,
  field: 15,
  call: 16,
};

const ASSIGNMENT_OPERATORS = ['+=', '-=', '*=', '/=', '%=', '&=', '|=', '^=', '<<=', '>>='];

const commaSep = (rule) => optional(commaSep1(rule));
const commaSep1 = (rule) => seq(rule, repeat(seq(',', rule)), optional(','));

module.exports = grammar({
  name: 'rattle',

  extras: ($) => [/\s/, $.line_comment, $.block_comment],

  // The order is that of `enum TokenType` in src/scanner.c.
  externals: ($) => [
    $.antt_text,
    $.block_comment,
    $.raw_string_literal,
    $.float_literal,
    $._kw_safe,
    $._kw_asm,
    $._kw_always,
    $._kw_canceled,
    $._kw_panics_only_if,
    $._kw_spec,
    $._kw_total_if,
    $._kw_pin,
    $._kw_level,
    $._kw_logic,
    $._kw_raw,
    $._kw_prove,
    $._kw_macro_rules,
    $.string_content,
    $._error_sentinel,
  ],

  word: ($) => $.identifier,

  supertypes: ($) => [$._expression, $._type, $._pattern, $._literal],

  inline: ($) => [
    $._path,
    $._type_identifier,
    $._field_identifier,
    $._non_special_token,
    $._declaration_statement,
    $._expression_ending_with_block,
  ],

  conflicts: ($) => [
    [$.visibility_modifier],
    [$._type, $.type_parameter],
    [$.function_type],
  ],

  rules: {
    source_file: ($) => repeat($._item),

    _item: ($) => choice($._declaration_statement, $.macro_invocation_item),

    // ------------------------------------------------------------------------------------------
    // Items

    _declaration_statement: ($) =>
      choice(
        $.const_item,
        $.macro_definition,
        $.empty_statement,
        $.attribute_item,
        $.inner_attribute_item,
        $.mod_item,
        $.foreign_mod_item,
        $.struct_item,
        $.enum_item,
        $.type_item,
        $.function_item,
        $.function_signature_item,
        $.impl_item,
        $.trait_item,
        $.static_item,
        $.use_declaration,
        $.extern_crate_declaration,
        $.ghost_block,
        $.ghost_item,
      ),

    macro_invocation_item: ($) =>
      prec(1, seq($._macro_head, choice(seq($._paren_tree, ';'), seq($._bracket_tree, ';'), $._brace_tree))),

    macro_definition: ($) =>
      seq(
        alias($._kw_macro_rules, 'macro_rules'),
        '!',
        field('name', $.identifier),
        choice(seq($._paren_tree, ';'), seq($._bracket_tree, ';'), $._brace_tree),
      ),

    empty_statement: (_) => ';',

    attribute_item: ($) => seq('#', '[', $.attribute, ']'),

    inner_attribute_item: ($) => seq('#', '!', '[', $.attribute, ']'),

    attribute: ($) =>
      seq(
        choice(alias('unsafe', $.identifier), $._path),
        optional(
          choice(seq('=', field('value', $._expression)), field('arguments', alias($._delim_tokens, $.token_tree))),
        ),
      ),

    mod_item: ($) =>
      seq(
        optional($.visibility_modifier),
        'mod',
        field('name', $.identifier),
        choice(';', field('body', $.declaration_list)),
      ),

    foreign_mod_item: ($) =>
      seq(
        optional($.visibility_modifier),
        optional('unsafe'),
        $.extern_modifier,
        choice(';', field('body', $.declaration_list)),
      ),

    declaration_list: ($) => seq('{', repeat($._item), '}'),

    struct_item: ($) =>
      seq(
        optional($.visibility_modifier),
        'struct',
        field('name', $._type_identifier),
        field('type_parameters', optional($.type_parameters)),
        choice(
          seq(optional($.where_clause), field('body', $.field_declaration_list)),
          seq(field('body', $.ordered_field_declaration_list), optional($.where_clause), ';'),
          seq(optional($.where_clause), ';'),
        ),
      ),

    enum_item: ($) =>
      seq(
        optional($.visibility_modifier),
        'enum',
        field('name', $._type_identifier),
        field('type_parameters', optional($.type_parameters)),
        optional($.where_clause),
        field('body', $.enum_variant_list),
      ),

    enum_variant_list: ($) =>
      seq('{', commaSep(seq(repeat($.attribute_item), $.enum_variant)), '}'),

    enum_variant: ($) =>
      seq(
        optional($.visibility_modifier),
        field('name', $.identifier),
        field('body', optional(choice($.field_declaration_list, $.ordered_field_declaration_list))),
        optional(seq('=', field('value', $._expression))),
      ),

    field_declaration_list: ($) =>
      seq('{', commaSep(seq(repeat($.attribute_item), choice($.field_declaration, $.ghost_field_declaration))), '}'),

    field_declaration: ($) =>
      seq(
        optional($.visibility_modifier),
        optional($.pin_modifier),
        field('name', $._field_identifier),
        ':',
        field('type', $._type),
      ),

    // `ghost even: { n % 2 ≡ 0 }`: a type's invariant.
    ghost_field_declaration: ($) =>
      seq(
        optional($.visibility_modifier),
        'ghost',
        field('name', $._field_identifier),
        ':',
        field('value', $.antt_block),
      ),

    ordered_field_declaration_list: ($) =>
      seq(
        '(',
        commaSep(
          seq(repeat($.attribute_item), optional($.visibility_modifier), optional($.pin_modifier), field('type', $._type)),
        ),
        ')',
      ),

    pin_modifier: ($) => alias($._kw_pin, 'pin'),

    extern_crate_declaration: ($) =>
      seq(
        optional($.visibility_modifier),
        'extern',
        $.crate,
        field('name', $.identifier),
        optional(seq('as', field('alias', choice($.identifier, '_')))),
        ';',
      ),

    const_item: ($) =>
      seq(
        optional($.visibility_modifier),
        'const',
        field('name', choice($.identifier, '_')),
        ':',
        field('type', $._type),
        optional(seq('=', field('value', $._expression))),
        ';',
      ),

    static_item: ($) =>
      seq(
        optional($.visibility_modifier),
        optional(choice('unsafe', alias($._kw_safe, 'safe'))),
        'static',
        optional($.mutable_specifier),
        field('name', choice($.identifier, '_')),
        ':',
        field('type', $._type),
        optional(seq('=', field('value', $._expression))),
        ';',
      ),

    type_item: ($) =>
      seq(
        optional($.visibility_modifier),
        'type',
        field('name', $._type_identifier),
        field('type_parameters', optional($.type_parameters)),
        optional($.trait_bounds),
        optional($.where_clause),
        optional(seq('=', field('type', $._type))),
        optional($.where_clause),
        ';',
      ),

    function_item: ($) =>
      seq(
        optional($.visibility_modifier),
        optional($.function_modifiers),
        $._function_head,
        field('body', $.block),
      ),

    function_signature_item: ($) =>
      seq(optional($.visibility_modifier), optional($.function_modifiers), $._function_head, ';'),

    _function_head: ($) =>
      seq(
        'fn',
        field('name', $.identifier),
        field('type_parameters', optional($.type_parameters)),
        field('parameters', $.parameters),
        optional(seq('->', field('return_type', $._type))),
        optional($.where_clause),
        repeat($.contract_clause),
      ),

    // In the order of Items.antt's `modifiers`. `extern "C"` belongs to the declaration there.
    function_modifiers: ($) =>
      choice(
        seq(
          choice('final', 'const', 'async', 'unsafe', alias($._kw_safe, 'safe'), alias($._kw_asm, 'asm')),
          optional($._more_modifiers),
        ),
        $.extern_modifier,
      ),

    _more_modifiers: ($) =>
      choice(
        seq(
          choice('final', 'const', 'async', 'unsafe', alias($._kw_safe, 'safe'), alias($._kw_asm, 'asm')),
          optional($._more_modifiers),
        ),
        $.extern_modifier,
      ),

    extern_modifier: ($) => seq('extern', optional($.string_literal)),

    // A contract: `requires* name { .. }`, `ghost limit: { ℕ }`, `for "label" { .. }`, ...
    contract_clause: ($) =>
      choice(
        seq(
          field('kind', choice('requires', 'ensures')),
          optional(field('raw', '*')),
          optional(field('name', $.identifier)),
          field('body', $.antt_block),
        ),
        seq(
          field(
            'kind',
            choice(
              alias($._kw_always, 'always'),
              alias($._kw_canceled, 'canceled'),
              alias($._kw_panics_only_if, 'panics_only_if'),
              alias($._kw_spec, 'spec'),
              alias($._kw_total_if, 'total_if'),
            ),
          ),
          optional(field('name', $.identifier)),
          field('body', $.antt_block),
        ),
        seq(field('kind', 'ghost'), field('name', $.identifier), ':', field('body', $.antt_block)),
        seq(field('kind', 'for'), field('name', $.string_literal), field('body', $.antt_block)),
      ),

    antt_block: ($) => seq('{', optional($.antt_text), '}'),

    // `ghost { from std.List use map };`
    ghost_block: ($) => seq(optional($.visibility_modifier), 'ghost', field('body', $.antt_block), ';'),

    // `ghost value: { Self → ℕ };`, `ghost Value = { ℕ };`
    ghost_item: ($) =>
      seq(
        optional($.visibility_modifier),
        'ghost',
        field('name', $.identifier),
        optional(seq(':', field('type', $.antt_block))),
        optional(seq('=', field('value', $.antt_block))),
        ';',
      ),

    impl_item: ($) =>
      seq(
        optional($.visibility_modifier),
        optional('unsafe'),
        'impl',
        field('type_parameters', optional($.type_parameters)),
        optional(choice('!', '?')),
        optional(
          seq(
            field('trait', choice($._type_identifier, $.scoped_type_identifier, $.generic_type)),
            'for',
          ),
        ),
        field('type', $._type),
        optional(seq('as', field('alias', $.identifier))),
        optional($.where_clause),
        choice(field('body', $.declaration_list), ';'),
      ),

    trait_item: ($) =>
      seq(
        optional($.visibility_modifier),
        optional('unsafe'),
        'trait',
        field('name', $._type_identifier),
        field('type_parameters', optional($.type_parameters)),
        field('bounds', optional($.trait_bounds)),
        optional($.where_clause),
        field('body', $.declaration_list),
      ),

    use_declaration: ($) =>
      seq(optional($.visibility_modifier), 'use', field('argument', $._use_clause), ';'),

    _use_clause: ($) =>
      choice($._path, $.use_as_clause, $.use_list, $.scoped_use_list, $.use_wildcard),

    scoped_use_list: ($) => seq(field('path', optional($._path)), '::', field('list', $.use_list)),

    use_list: ($) => seq('{', commaSep($._use_clause), '}'),

    use_as_clause: ($) => seq(field('path', $._path), 'as', field('alias', choice($.identifier, '_'))),

    use_wildcard: ($) => seq(optional(seq(optional($._path), '::')), '*'),

    visibility_modifier: ($) =>
      seq('pub', optional(seq('(', choice($.self, $.super, $.crate, seq('in', $._path)), ')'))),

    // ------------------------------------------------------------------------------------------
    // Generics

    type_parameters: ($) =>
      seq(
        '<',
        commaSep(
          seq(
            repeat($.attribute_item),
            choice($.lifetime_parameter, $.const_parameter, $.level_parameter, $.type_parameter),
          ),
        ),
        '>',
      ),

    lifetime_parameter: ($) => seq(field('name', $.lifetime), optional(field('bounds', $.trait_bounds))),

    const_parameter: ($) =>
      seq(
        'const',
        field('name', $.identifier),
        ':',
        field('type', $._type),
        optional(seq('=', field('value', choice($.block, $._literal, $.negative_literal, $._type)))),
      ),

    // `level L`, a universe level that AnTT sees.
    level_parameter: ($) => seq(alias($._kw_level, 'level'), field('name', $.identifier)),

    type_parameter: ($) =>
      seq(
        field('name', $._type_identifier),
        optional(field('bounds', $.trait_bounds)),
        optional(seq('=', field('default_type', $._type))),
      ),

    where_clause: ($) =>
      prec.right(choice(
        seq('where', optional(seq($.where_predicate, repeat(seq(',', $.where_predicate)), optional(',')))),
        seq($.logic_predicate, repeat(seq(',', $.where_predicate)), optional(',')),
      )),

    where_predicate: ($) =>
      choice(
        $.logic_predicate,
        $.level_predicate,
        seq(
          optional($.for_lifetimes),
          field('left', choice($.lifetime, $._type)),
          field('bounds', $.trait_bounds),
        ),
      ),

    // `logic L`
    logic_predicate: ($) => seq(alias($._kw_logic, 'logic'), field('name', $.identifier)),

    // `L >= 1`
    level_predicate: ($) =>
      seq(field('left', $.identifier), '>=', field('right', $._expression)),

    trait_bounds: ($) =>
      prec.right(seq(':', optional(seq($._bound, repeat(seq('+', $._bound)), optional('+'))))),

    _bound: ($) =>
      choice(
        $.lifetime,
        $.use_bounds,
        $._trait_bound,
      ),

    _trait_bound: ($) =>
      choice(
        $._type,
        $.higher_ranked_trait_bound,
        $.removed_trait_bound,
      ),

    removed_trait_bound: ($) => seq('?', $._type),

    higher_ranked_trait_bound: ($) =>
      seq(optional('?'), $.for_lifetimes, field('value', $._type)),

    use_bounds: ($) => seq('use', '<', commaSep(choice($.lifetime, $._path)), '>'),

    for_lifetimes: ($) => seq('for', '<', commaSep($.lifetime), '>'),

    // ------------------------------------------------------------------------------------------
    // Types

    _type: ($) =>
      choice(
        $.abstract_type,
        $.reference_type,
        $.pointer_type,
        $.generic_type,
        $.scoped_type_identifier,
        $.tuple_type,
        $.unit_type,
        $.array_type,
        $.function_type,
        $._type_identifier,
        $.macro_invocation,
        $.never_type,
        $.dynamic_type,
        $.bounded_type,
        $.inferred_type,
        alias($._self_type, $.type_identifier),
      ),

    _self_type: (_) => 'Self',

    inferred_type: (_) => '_',

    never_type: (_) => '!',

    bracketed_type: ($) => seq('<', choice($._type, $.qualified_type), '>'),

    qualified_type: ($) => seq(field('type', $._type), 'as', field('alias', $._type)),

    generic_type: ($) =>
      prec(
        1,
        seq(
          field('type', choice($._type_identifier, $.scoped_type_identifier, alias($._self_type, $.type_identifier))),
          field('type_arguments', $.type_arguments),
        ),
      ),

    generic_type_with_turbofish: ($) =>
      seq(
        field('type', choice($._type_identifier, $.scoped_identifier)),
        '::',
        field('type_arguments', $.type_arguments),
      ),

    bounded_type: ($) =>
      prec.left(-1, seq(choice($.lifetime, $._type, $.use_bounds), '+', choice($.lifetime, $._type, $.use_bounds, $.higher_ranked_trait_bound))),

    type_arguments: ($) =>
      seq(
        '<',
        commaSep(
          choice(
            $._type,
            $.type_binding,
            $.lifetime,
            $._literal,
            $.negative_literal,
            $.block,
            $.trait_bound_argument,
          ),
        ),
        '>',
      ),

    type_binding: ($) =>
      seq(
        field('name', $._type_identifier),
        field('type_arguments', optional($.type_arguments)),
        '=',
        field('type', $._type),
      ),

    // `Item: Clone`, in type arguments.
    trait_bound_argument: ($) => seq(field('type', $._type), field('bounds', $.trait_bounds)),

    reference_type: ($) =>
      seq(
        choice('&', alias('&&', '&')),
        optional($.lifetime),
        optional(choice($.mutable_specifier, seq($.pin_modifier, optional(choice($.mutable_specifier, 'const'))))),
        field('type', $._type),
      ),

    pointer_type: ($) => seq('*', choice('const', $.mutable_specifier), field('type', $._type)),

    function_type: ($) =>
      seq(
        optional($.for_lifetimes),
        prec(
          PREC.call,
          seq(
            choice(
              field('trait', choice($._type_identifier, $.scoped_type_identifier, $.generic_type)),
              seq(optional('unsafe'), optional($.extern_modifier), 'fn', optional($.type_arguments)),
            ),
            field('parameters', alias($._fn_inputs, $.parameters)),
          ),
        ),
        optional(seq('->', field('return_type', $._type))),
      ),

    // Their names mean nothing.
    _fn_inputs: ($) =>
      seq('(', commaSep(choice($._type, seq(field('name', choice($.identifier, '_')), ':', $._type))), ')'),

    tuple_type: ($) => seq('(', commaSep1($._type), ')'),

    unit_type: (_) => seq('(', ')'),

    array_type: ($) =>
      seq('[', field('element', $._type), optional(seq(';', field('length', $._expression))), ']'),

    abstract_type: ($) =>
      prec(
        PREC.unary,
        seq(
          'impl',
          field('trait', choice($.lifetime, $.higher_ranked_trait_bound, $._type_identifier, $.scoped_type_identifier, $.removed_trait_bound, $.generic_type, $.function_type, $.tuple_type, $.bounded_type)),
        ),
      ),

    dynamic_type: ($) =>
      prec(
        PREC.unary,
        seq(
          'dyn',
          field('trait', choice($.higher_ranked_trait_bound, $._type_identifier, $.scoped_type_identifier, $.generic_type, $.function_type, $.tuple_type, $.bounded_type)),
        ),
      ),

    mutable_specifier: (_) => 'mut',

    // ------------------------------------------------------------------------------------------
    // Macros

    _macro_head: ($) =>
      seq(field('macro', choice($.scoped_identifier, $.identifier)), '!'),

    macro_invocation: ($) =>
      seq($._macro_head, alias($._delim_tokens, $.token_tree)),

    _delim_tokens: ($) => choice($._paren_tree, $._bracket_tree, $._brace_tree),

    _paren_tree: ($) => seq('(', repeat($._tokens), ')'),
    _bracket_tree: ($) => seq('[', repeat($._tokens), ']'),
    _brace_tree: ($) => seq('{', repeat($._tokens), '}'),

    token_tree: ($) => $._delim_tokens,

    _tokens: ($) => choice($.token_tree, $._non_special_token),

    _non_special_token: ($) =>
      choice(
        $._literal,
        $.identifier,
        $.lifetime,
        $.metavariable,
        $.mutable_specifier,
        $.self,
        $.super,
        $.crate,
        alias($._self_type, $.identifier),
        prec.right(
          repeat1(
            choice(
              '$', '::', '+', '-', '*', '/', '%', '^', '!', '&', '|', '&&', '||', '<<', '>>', '+=',
              '-=', '*=', '/=', '%=', '^=', '&=', '|=', '<<=', '>>=', '=', '==', '!=', '>', '<', '>=',
              '<=', '@', '_', '.', '..', '..=', ',', ';', ':', '->', '=>', '#', '?', '\'',
              $._unknown_token,
            ),
          ),
        ),
      ),

    // Characters that aren't Rattle tokens, such as `≡` in a contract that a macro writes.
    _unknown_token: (_) => token(prec(-1, /[^\s()\[\]{}a-zA-Z0-9_'"$:+\-*/%^!&|=<>@.,;#?]+/)),

    metavariable: (_) => /\$[a-zA-Z_]\w*/,

    // ------------------------------------------------------------------------------------------
    // Statements

    block: ($) =>
      seq(
        optional(seq(alias($.lifetime, $.label), ':')),
        '{',
        repeat($._statement),
        optional($._expression),
        '}',
      ),

    _statement: ($) =>
      choice($.expression_statement, $.let_declaration, $.macro_statement, $._declaration_statement),

    expression_statement: ($) =>
      choice(seq($._expression, ';'), prec(1, $._expression_ending_with_block)),

    // `assert! { .. }` needs no `;`.
    macro_statement: ($) => prec(1, seq($._macro_head, alias($._brace_tree, $.token_tree))),

    let_declaration: ($) =>
      seq(
        'let',
        field('pattern', $._pattern),
        optional(seq(':', field('type', $._type))),
        optional(seq('=', field('value', $._expression))),
        optional(seq('else', field('alternative', $.block))),
        ';',
      ),

    // ------------------------------------------------------------------------------------------
    // Expressions

    _expression_except_range: ($) =>
      choice(
        $.unary_expression,
        $.reference_expression,
        $.try_expression,
        $.binary_expression,
        $.assignment_expression,
        $.compound_assignment_expr,
        $.type_cast_expression,
        $.call_expression,
        $.return_expression,
        $._literal,
        prec.left($.identifier),
        prec.left(alias($._self_type, $.identifier)),
        $.self,
        $.scoped_identifier,
        $.generic_function,
        $.await_expression,
        $.field_expression,
        $.array_expression,
        $.tuple_expression,
        prec(1, $.macro_invocation),
        $.prove_expression,
        $.unit_expression,
        $.break_expression,
        $.continue_expression,
        $.index_expression,
        $.closure_expression,
        $.parenthesized_expression,
        $.struct_expression,
        $._expression_ending_with_block,
      ),

    _expression: ($) => choice($._expression_except_range, $.range_expression),

    _expression_ending_with_block: ($) =>
      choice(
        $.unsafe_block,
        $.async_block,
        $.const_block,
        $.block,
        $.if_expression,
        $.match_expression,
        $.while_expression,
        $.loop_expression,
        $.for_expression,
        $.do_finally_expression,
      ),

    // `prove! { IsSmall n };`
    prove_expression: ($) => seq(alias($._kw_prove, 'prove'), '!', field('body', $.antt_block)),

    scoped_identifier: ($) =>
      seq(
        field(
          'path',
          optional(choice($._path, $.bracketed_type, alias($.generic_type_with_turbofish, $.generic_type))),
        ),
        '::',
        field('name', choice($.identifier, $.super, $.self, $.crate, alias($._self_type, $.identifier))),
      ),

    scoped_type_identifier_in_expression_position: ($) =>
      prec(
        -2,
        seq(
          field('path', optional(choice($._path, alias($.generic_type_with_turbofish, $.generic_type)))),
          '::',
          field('name', $._type_identifier),
        ),
      ),

    scoped_type_identifier: ($) =>
      seq(
        field(
          'path',
          optional(
            choice(
              $._path,
              alias($.generic_type_with_turbofish, $.generic_type),
              $.bracketed_type,
              $.generic_type,
            ),
          ),
        ),
        '::',
        field('name', $._type_identifier),
      ),

    _path: ($) =>
      choice(
        $.self,
        alias($._self_type, $.identifier),
        $.super,
        $.crate,
        $.identifier,
        $.scoped_identifier,
      ),

    range_expression: ($) =>
      prec.left(
        PREC.range,
        choice(
          seq($._expression, choice('..', '..='), $._expression),
          seq($._expression, '..'),
          seq(choice('..', '..='), $._expression),
          '..',
        ),
      ),

    unary_expression: ($) => prec(PREC.unary, seq(choice('-', '*', '!'), $._expression)),

    try_expression: ($) => prec(PREC.try, seq($._expression, '?')),

    reference_expression: ($) =>
      prec(
        PREC.unary,
        seq(
          choice('&', alias('&&', '&')),
          optional(
            choice(
              seq(alias($._kw_raw, 'raw'), choice('const', $.mutable_specifier)),
              seq($.pin_modifier, choice('const', $.mutable_specifier)),
              $.mutable_specifier,
            ),
          ),
          field('value', $._expression),
        ),
      ),

    binary_expression: ($) => {
      const table = [
        [PREC.and, '&&'],
        [PREC.or, '||'],
        [PREC.bitand, '&'],
        [PREC.bitor, '|'],
        [PREC.bitxor, '^'],
        [PREC.comparative, choice('==', '!=', '<', '<=', '>', '>=')],
        [PREC.shift, choice('<<', '>>')],
        [PREC.additive, choice('+', '-')],
        [PREC.multiplicative, choice('*', '/', '%')],
      ];
      return choice(
        ...table.map(([precedence, operator]) =>
          prec.left(
            precedence,
            seq(field('left', $._expression), field('operator', operator), field('right', $._expression)),
          ),
        ),
      );
    },

    assignment_expression: ($) =>
      prec.right(PREC.assign, seq(field('left', $._expression), '=', field('right', $._expression))),

    compound_assignment_expr: ($) =>
      prec.right(
        PREC.assign,
        seq(
          field('left', $._expression),
          field('operator', choice(...ASSIGNMENT_OPERATORS)),
          field('right', $._expression),
        ),
      ),

    type_cast_expression: ($) =>
      prec.left(PREC.cast, seq(field('value', $._expression), 'as', field('type', $._type))),

    return_expression: ($) => choice(prec.left(seq('return', $._expression)), prec(-1, 'return')),

    call_expression: ($) =>
      prec(PREC.call, seq(field('function', $._expression_except_range), field('arguments', $.arguments))),

    arguments: ($) => seq('(', commaSep(seq(repeat($.attribute_item), $._expression)), ')'),

    array_expression: ($) =>
      seq(
        '[',
        repeat($.attribute_item),
        choice(
          seq($._expression, ';', field('length', $._expression)),
          seq(commaSep($._expression)),
        ),
        ']',
      ),

    parenthesized_expression: ($) => seq('(', repeat($.attribute_item), $._expression, ')'),

    tuple_expression: ($) =>
      seq(
        '(',
        repeat($.attribute_item),
        seq($._expression, ','),
        repeat(seq($._expression, ',')),
        optional($._expression),
        ')',
      ),

    unit_expression: (_) => seq('(', ')'),

    struct_expression: ($) =>
      seq(
        field(
          'name',
          choice(
            $._type_identifier,
            alias($._self_type, $.type_identifier),
            alias($.scoped_type_identifier_in_expression_position, $.scoped_type_identifier),
            $.generic_type_with_turbofish,
          ),
        ),
        field('body', $.field_initializer_list),
      ),

    field_initializer_list: ($) =>
      seq(
        '{',
        commaSep(choice($.shorthand_field_initializer, $.field_initializer, $.base_field_initializer)),
        '}',
      ),

    shorthand_field_initializer: ($) => seq(repeat($.attribute_item), $.identifier),

    field_initializer: ($) =>
      seq(
        repeat($.attribute_item),
        field('field', choice($._field_identifier, $.integer_literal)),
        ':',
        field('value', $._expression),
      ),

    base_field_initializer: ($) => seq('..', optional($._expression)),

    if_expression: ($) =>
      prec.right(
        seq(
          'if',
          field('condition', $._condition),
          field('consequence', $.block),
          optional(field('alternative', $.else_clause)),
        ),
      ),

    // `let` tests stand in conditions, alone or joined by `&&`.
    _condition: ($) => choice($._expression, $.let_condition, alias($._let_chain, $.let_chain)),

    let_condition: ($) =>
      seq('let', field('pattern', $._pattern), '=', field('value', prec.left(PREC.and, $._expression))),

    _let_chain: ($) =>
      prec.left(
        PREC.and,
        choice(
          seq($._let_chain, '&&', $.let_condition),
          seq($._let_chain, '&&', $._expression),
          seq($.let_condition, '&&', $._expression),
          seq($.let_condition, '&&', $.let_condition),
          seq($._expression, '&&', $.let_condition),
        ),
      ),

    else_clause: ($) => seq('else', choice($.block, $.if_expression)),

    match_expression: ($) => seq('match', field('value', $._expression), field('body', $.match_block)),

    match_block: ($) =>
      seq(
        '{',
        optional(seq(repeat($.match_arm), alias($.last_match_arm, $.match_arm))),
        '}',
      ),

    match_arm: ($) =>
      prec.right(
        seq(
          repeat($.attribute_item),
          field('pattern', $.match_pattern),
          '=>',
          choice(seq(field('value', $._expression), ','), field('value', prec(1, $._expression_ending_with_block))),
        ),
      ),

    last_match_arm: ($) =>
      seq(
        repeat($.attribute_item),
        field('pattern', $.match_pattern),
        '=>',
        field('value', $._expression),
        optional(','),
      ),

    match_pattern: ($) => seq($._pattern, optional(seq('if', field('condition', $._condition)))),

    while_expression: ($) =>
      seq(
        optional(seq(alias($.lifetime, $.label), ':')),
        'while',
        field('condition', $._condition),
        field('body', $.block),
      ),

    loop_expression: ($) => seq(optional(seq(alias($.lifetime, $.label), ':')), 'loop', field('body', $.block)),

    for_expression: ($) =>
      seq(
        optional(seq(alias($.lifetime, $.label), ':')),
        'for',
        field('pattern', $._pattern),
        'in',
        field('value', $._expression),
        field('body', $.block),
      ),

    // `do { .. } finally { .. }`
    do_finally_expression: ($) =>
      seq('do', field('body', $.block), 'finally', field('finally', $.block)),

    const_block: ($) => seq('const', field('body', $.block)),

    closure_expression: ($) =>
      prec(
        PREC.closure,
        seq(
          optional('async'),
          optional('move'),
          field('parameters', $.closure_parameters),
          choice(
            seq(
              optional(seq('->', field('return_type', $._type))),
              repeat1($.contract_clause),
              field('body', $.block),
            ),
            seq('->', field('return_type', $._type), field('body', $.block)),
            field('body', $._expression),
          ),
        ),
      ),

    closure_parameters: ($) =>
      choice(
        '||',
        seq(
          '|',
          commaSep(seq(repeat($.attribute_item), $.parameter)),
          '|',
        ),
      ),

    break_expression: ($) => prec.left(seq('break', optional(alias($.lifetime, $.label)), optional($._expression))),

    continue_expression: ($) => prec.left(seq('continue', optional(alias($.lifetime, $.label)))),

    index_expression: ($) => prec(PREC.call, seq($._expression, '[', $._expression, ']')),

    await_expression: ($) => prec(PREC.field, seq($._expression, '.', 'await')),

    field_expression: ($) =>
      prec(
        PREC.field,
        seq(
          field('value', $._expression),
          '.',
          field('field', choice($._field_identifier, $.integer_literal)),
        ),
      ),

    generic_function: ($) =>
      prec(
        1,
        seq(
          field('function', choice($.identifier, $.scoped_identifier, $.field_expression)),
          '::',
          field('type_arguments', $.type_arguments),
        ),
      ),

    unsafe_block: ($) => seq('unsafe', $.block),

    async_block: ($) => seq('async', optional('move'), repeat($.contract_clause), $.block),

    // ------------------------------------------------------------------------------------------
    // Parameters

    parameters: ($) =>
      seq(
        '(',
        commaSep(
          seq(
            repeat($.attribute_item),
            choice($.parameter, $.self_parameter),
          ),
        ),
        ')',
      ),

    self_parameter: ($) =>
      choice(
        seq(
          choice('&', alias('&&', '&')),
          optional($.lifetime),
          optional(choice($.mutable_specifier, seq($.pin_modifier, optional(choice($.mutable_specifier, 'const'))))),
          $.self,
        ),
        seq(optional($.mutable_specifier), $.self),
      ),

    // A parameter's type may be left out, as in a closure's.
    parameter: ($) =>
      choice(
        seq(field('pattern', $._pattern), optional(seq(':', field('type', $._type)))),
        seq(optional($.mutable_specifier), field('pattern', $.self), ':', field('type', $._type)),
      ),

    // ------------------------------------------------------------------------------------------
    // Patterns

    _pattern: ($) =>
      choice(
        $._literal_pattern,
        $.identifier,
        alias($._self_type, $.identifier),
        $.scoped_identifier,
        $.generic_pattern,
        $.tuple_pattern,
        $.tuple_struct_pattern,
        $.struct_pattern,
        $.ref_pattern,
        $.slice_pattern,
        $.captured_pattern,
        $.reference_pattern,
        $.remaining_field_pattern,
        $.mut_pattern,
        $.pin_pattern,
        $.range_pattern,
        $.or_pattern,
        $.const_block,
        $.macro_invocation,
        '_',
      ),

    generic_pattern: ($) =>
      seq(
        choice($.identifier, $.scoped_identifier),
        '::',
        field('type_arguments', $.type_arguments),
      ),

    tuple_pattern: ($) => seq('(', commaSep(choice($._pattern, $.closure_expression)), ')'),

    slice_pattern: ($) => seq('[', commaSep($._pattern), ']'),

    tuple_struct_pattern: ($) =>
      seq(
        field('type', choice($.identifier, $.scoped_identifier, alias($.generic_type_with_turbofish, $.generic_type))),
        '(',
        commaSep($._pattern),
        ')',
      ),

    struct_pattern: ($) =>
      seq(
        field('type', choice($._type_identifier, alias($._self_type, $.type_identifier), $.scoped_type_identifier)),
        '{',
        commaSep(choice($.field_pattern, $.remaining_field_pattern)),
        '}',
      ),

    field_pattern: ($) =>
      seq(
        repeat($.attribute_item),
        optional('ref'),
        optional(choice($.mutable_specifier, seq($.pin_modifier, optional(choice($.mutable_specifier, 'const'))))),
        choice(
          field('name', alias($.identifier, $.shorthand_field_identifier)),
          seq(
            field('name', choice($._field_identifier, $.integer_literal)),
            ':',
            field('pattern', $._pattern),
          ),
        ),
      ),

    remaining_field_pattern: (_) => '..',

    mut_pattern: ($) => prec(-1, seq($.mutable_specifier, $._pattern)),

    // `pin mut x`, a binding that may not move.
    pin_pattern: ($) =>
      seq($.pin_modifier, optional(choice($.mutable_specifier, 'const')), $.identifier),

    range_pattern: ($) =>
      choice(
        seq(
          field('left', $._range_pattern_bound),
          choice(seq(choice('..=', '..'), field('right', $._range_pattern_bound)), '..'),
        ),
        seq(choice('..=', '..'), field('right', $._range_pattern_bound)),
      ),

    _range_pattern_bound: ($) =>
      choice($._literal_pattern, $._path, $.const_block),

    ref_pattern: ($) => seq('ref', $._pattern),

    captured_pattern: ($) => seq($.identifier, '@', $._pattern),

    reference_pattern: ($) =>
      seq(choice('&', alias('&&', '&')), choice(seq($.mutable_specifier, $._pattern), $._pattern)),

    or_pattern: ($) => prec.left(-2, choice(seq($._pattern, '|', $._pattern), seq('|', $._pattern))),

    // ------------------------------------------------------------------------------------------
    // Literals

    _literal: ($) =>
      choice(
        $.string_literal,
        $.raw_string_literal,
        $.char_literal,
        $.boolean_literal,
        $.integer_literal,
        $.float_literal,
      ),

    _literal_pattern: ($) =>
      choice(
        $.string_literal,
        $.raw_string_literal,
        $.char_literal,
        $.boolean_literal,
        $.integer_literal,
        $.float_literal,
        $.negative_literal,
      ),

    negative_literal: ($) => seq('-', choice($.integer_literal, $.float_literal)),

    integer_literal: (_) => token(/[0-9][a-zA-Z0-9_]*/),

    string_literal: ($) =>
      seq(alias(/[bc]?"/, '"'), repeat(choice($.escape_sequence, $.string_content)), token.immediate('"')),

    escape_sequence: (_) =>
      token.immediate(seq('\\', choice(/[^xu]/, /u\{[0-9a-fA-F_]+\}/, /x[0-9a-fA-F]{2}/))),

    char_literal: (_) =>
      token(
        seq(
          optional('b'),
          '\'',
          choice(
            seq('\\', choice(/[^xu]/, /u\{[0-9a-fA-F_]+\}/, /x[0-9a-fA-F]{2}/)),
            /[^\\']/,
          ),
          '\'',
        ),
      ),

    boolean_literal: (_) => choice('true', 'false'),

    // ------------------------------------------------------------------------------------------
    // Words

    lifetime: (_) => token(seq('\'', /[a-zA-Z_][a-zA-Z0-9_]*/)),

    identifier: (_) => /(r#)?[a-zA-Z_][a-zA-Z0-9_]*/,

    _type_identifier: ($) => alias($.identifier, $.type_identifier),
    _field_identifier: ($) => alias($.identifier, $.field_identifier),

    self: (_) => 'self',
    super: (_) => 'super',
    crate: (_) => 'crate',

    line_comment: (_) => token(seq('//', /[^\n]*/)),
  },
});
