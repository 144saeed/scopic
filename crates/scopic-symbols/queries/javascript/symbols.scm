; ScOpic symbols for JavaScript (§7.3).
(class_declaration name: (identifier) @name) @container.class @definition.class
(class_body (method_definition name: (_) @name) @definition.method)

(function_declaration name: (identifier) @name) @definition.function
(generator_function_declaration name: (identifier) @name) @definition.function

; `const f = () => …` and `const f = function () {…}` count as functions.
(lexical_declaration
  (variable_declarator
    name: (identifier) @name
    value: [(arrow_function) (function_expression)])) @definition.function
(variable_declaration
  (variable_declarator
    name: (identifier) @name
    value: [(arrow_function) (function_expression)])) @definition.function
