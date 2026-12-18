; ScOpic symbols for C (§7.3). Flat namespace; `static` functions are included.
(function_definition
  declarator: (function_declarator declarator: (identifier) @name)) @definition.function
(function_definition
  declarator: (pointer_declarator
    declarator: (function_declarator declarator: (identifier) @name))) @definition.function

; Prototypes are declarations; a definition of the same name wins.
(declaration
  declarator: (function_declarator declarator: (identifier) @name)) @declaration.function
(declaration
  declarator: (pointer_declarator
    declarator: (function_declarator declarator: (identifier) @name))) @declaration.function

(struct_specifier
  name: (type_identifier) @name
  body: (field_declaration_list)) @definition.struct
(union_specifier
  name: (type_identifier) @name
  body: (field_declaration_list)) @definition.struct
(enum_specifier
  name: (type_identifier) @name
  body: (enumerator_list)) @definition.enum
(type_definition
  declarator: (type_identifier) @name) @definition.type

(preproc_function_def name: (identifier) @name) @definition.macro
(preproc_def name: (identifier) @name) @definition.macro
