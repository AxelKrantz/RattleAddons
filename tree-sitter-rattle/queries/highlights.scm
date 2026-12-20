; Colors for Rattle, with Neovim's capture names. Of two patterns for one node the later wins.

; Names, by their spelling first

(identifier) @variable

((identifier) @constant
 (#match? @constant "^[A-Z][A-Z0-9_]+$"))

((identifier) @type
 (#match? @type "^[A-Z]"))

((identifier) @type.builtin
 (#any-of? @type.builtin
  "u8" "u16" "u32" "u64" "u128" "usize" "i8" "i16" "i32" "i64" "i128" "isize"
  "f32" "f64" "bool" "char" "str"))

(type_identifier) @type
((type_identifier) @type.builtin
 (#any-of? @type.builtin
  "u8" "u16" "u32" "u64" "u128" "usize" "i8" "i16" "i32" "i64" "i128" "isize"
  "f32" "f64" "bool" "char" "str"))

(field_identifier) @property
(shorthand_field_identifier) @property
(lifetime) @label
(label) @label
(metavariable) @variable.parameter

(self) @variable.builtin
(crate) @module.builtin
(super) @module.builtin

; Definitions

(function_item name: (identifier) @function)
(function_signature_item name: (identifier) @function)
(macro_definition name: (identifier) @function.macro)
(mod_item name: (identifier) @module)
(const_item name: (identifier) @constant)
(static_item name: (identifier) @constant)
(enum_variant name: (identifier) @constant)
(ghost_item name: (identifier) @property)
(ghost_field_declaration name: (field_identifier) @property)
(type_parameter name: (type_identifier) @type)
(level_parameter name: (identifier) @type)
(logic_predicate name: (identifier) @type)
(parameter pattern: (identifier) @variable.parameter)
(closure_parameters (parameter pattern: (identifier) @variable.parameter))

; Uses

(call_expression function: (identifier) @function.call)
(call_expression
  function: (scoped_identifier name: (identifier) @function.call))
(call_expression
  function: (field_expression field: (field_identifier) @function.method.call))
(generic_function function: (identifier) @function.call)
(generic_function
  function: (scoped_identifier name: (identifier) @function.call))
(generic_function
  function: (field_expression field: (field_identifier) @function.method.call))

(macro_invocation macro: (identifier) @function.macro)
(macro_invocation macro: (scoped_identifier name: (identifier) @function.macro))
(macro_invocation_item macro: (identifier) @function.macro)
(macro_invocation_item macro: (scoped_identifier name: (identifier) @function.macro))
(macro_statement macro: (identifier) @function.macro)
(macro_statement macro: (scoped_identifier name: (identifier) @function.macro))
(macro_invocation "!" @function.macro)
(macro_invocation_item "!" @function.macro)
(macro_statement "!" @function.macro)
(prove_expression "prove" @function.macro "!" @function.macro)
(macro_definition "macro_rules" @function.macro "!" @function.macro)

(scoped_identifier path: (identifier) @module)
(scoped_identifier
  path: (identifier) @type
  (#match? @type "^[A-Z]"))
(scoped_type_identifier path: (identifier) @module)
(scoped_use_list path: (identifier) @module)
(use_as_clause alias: (identifier) @module)
(attribute (identifier) @attribute)
(attribute (scoped_identifier name: (identifier) @attribute))

; Contracts

(contract_clause name: (identifier) @label)
(contract_clause kind: _ @keyword.contract)
(antt_text) @embedded

; Keywords

[
  "as" "async" "await" "break" "const" "continue" "do" "dyn" "else" "enum" "extern" "final"
  "finally" "fn" "for" "ghost" "if" "impl" "in" "let" "loop" "match" "mod" "move" "pub" "ref"
  "return" "static" "struct" "trait" "type" "unsafe" "use" "where" "while"
  "safe" "asm" "level" "logic" "raw" "pin"
] @keyword

["requires" "ensures" "always" "canceled" "panics_only_if" "spec" "total_if"] @keyword.contract

(mutable_specifier) @keyword.modifier
(pin_modifier) @keyword.modifier

["fn"] @keyword.function
["return"] @keyword.return
["if" "else" "match"] @keyword.conditional
["for" "while" "loop" "break" "continue"] @keyword.repeat
["use" "mod" "extern"] @keyword.import
(contract_clause kind: "for" @keyword.contract)
(contract_clause kind: "ghost" @keyword.contract)

; Literals

[(string_literal) (raw_string_literal)] @string
(escape_sequence) @string.escape
(char_literal) @character
[(integer_literal) (float_literal)] @number
(boolean_literal) @boolean

; Comments

(line_comment) @comment
(block_comment) @comment
((line_comment) @comment.documentation
 (#match? @comment.documentation "^//[/!]"))

; Punctuation and operators

["(" ")" "[" "]" "{" "}"] @punctuation.bracket
(type_arguments ["<" ">"] @punctuation.bracket)
(type_parameters ["<" ">"] @punctuation.bracket)
["," "." ":" "::" ";" "->" "=>"] @punctuation.delimiter
(attribute_item "#" @punctuation.special)
(inner_attribute_item "#" @punctuation.special)

[
  "*" "&" "&&" "||" "!" "-" "+" "/" "%" "^" "|" "<<" ">>" "==" "!=" "<" "<=" ">" ">="
  "=" "+=" "-=" "*=" "/=" "%=" "&=" "|=" "^=" "<<=" ">>=" ".." "..=" "?" "@"
] @operator
