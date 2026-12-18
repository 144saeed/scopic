; ScOpic symbols for C++ (§7.3). Containers: namespaces, classes, structs.
; Out-of-line definitions (`void ns::Foo::bar()`) are qualified from their declarator.
(namespace_definition
  name: [(namespace_identifier) (nested_namespace_specifier)] @name) @container.module

(class_specifier
  name: (type_identifier) @name
  body: (field_declaration_list)) @container.class @definition.class
(struct_specifier
  name: (type_identifier) @name
  body: (field_declaration_list)) @container.struct @definition.struct
(union_specifier
  name: (type_identifier) @name
  body: (field_declaration_list)) @definition.struct
(enum_specifier
  name: (type_identifier) @name
  body: (enumerator_list)) @definition.enum

(function_definition
  declarator: (function_declarator
    declarator: [(identifier) (field_identifier) (qualified_identifier)
                 (destructor_name) (operator_name)] @name)) @definition.function
(function_definition
  declarator: (pointer_declarator
    declarator: (function_declarator
      declarator: [(identifier) (field_identifier) (qualified_identifier)] @name))) @definition.function
(function_definition
  declarator: (reference_declarator
    (function_declarator
      declarator: [(identifier) (field_identifier) (qualified_identifier)] @name))) @definition.function

; Declarations: in-class method declarations and free prototypes.
(field_declaration
  declarator: (function_declarator
    declarator: [(field_identifier) (destructor_name) (operator_name)] @name)) @declaration.method
(declaration
  declarator: (function_declarator
    declarator: [(identifier) (qualified_identifier)
                 (destructor_name) (operator_name)] @name)) @declaration.function

(type_definition declarator: (type_identifier) @name) @definition.type
(alias_declaration name: (type_identifier) @name) @definition.type
(preproc_function_def name: (identifier) @name) @definition.macro
