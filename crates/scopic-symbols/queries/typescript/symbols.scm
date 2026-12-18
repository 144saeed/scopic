; ScOpic symbols for TypeScript and TSX (§7.3).
(internal_module name: (_) @name) @container.module @definition.module
(module name: (_) @name) @container.module

(class_declaration name: (_) @name) @container.class @definition.class
(abstract_class_declaration name: (_) @name) @container.class @definition.class
(interface_declaration name: (_) @name) @container.interface @definition.interface
(class_body (method_definition name: (_) @name) @definition.method)

(function_declaration name: (identifier) @name) @definition.function
(generator_function_declaration name: (identifier) @name) @definition.function
(function_signature name: (identifier) @name) @declaration.function

; `const f = () => …` and `const f = function () {…}` count as functions.
(lexical_declaration
  (variable_declarator
    name: (identifier) @name
    value: [(arrow_function) (function_expression)])) @definition.function
(variable_declaration
  (variable_declarator
    name: (identifier) @name
    value: [(arrow_function) (function_expression)])) @definition.function

(type_alias_declaration name: (_) @name) @definition.type
(enum_declaration name: (_) @name) @definition.enum
