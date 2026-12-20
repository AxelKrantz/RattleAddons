; Scopes

[
  (function_item)
  (closure_expression)
  (block)
  (impl_item)
  (trait_item)
  (mod_item)
  (match_arm)
  (for_expression)
  (while_expression)
] @local.scope

; Definitions

(parameter pattern: (identifier) @local.definition)
(closure_parameters (parameter pattern: (identifier) @local.definition))
(self_parameter (self) @local.definition)

(let_declaration pattern: (identifier) @local.definition)
(let_declaration (tuple_pattern (identifier) @local.definition))
(let_declaration (tuple_struct_pattern (identifier) @local.definition))
(let_declaration (mut_pattern (identifier) @local.definition))
(let_declaration (pin_pattern (identifier) @local.definition))
(let_condition pattern: (identifier) @local.definition)
(let_condition (tuple_struct_pattern (identifier) @local.definition))
(for_expression pattern: (identifier) @local.definition)
(match_pattern (identifier) @local.definition)
(match_pattern (tuple_struct_pattern (identifier) @local.definition))
(captured_pattern (identifier) @local.definition)

(type_parameter name: (type_identifier) @local.definition)
(level_parameter name: (identifier) @local.definition)
(const_parameter name: (identifier) @local.definition)
(function_item name: (identifier) @local.definition)
(const_item name: (identifier) @local.definition)
(static_item name: (identifier) @local.definition)

; References

(identifier) @local.reference
(type_identifier) @local.reference
