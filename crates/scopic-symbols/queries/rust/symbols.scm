    (mod_item
      name: (identifier) @name) @container.module

    (impl_item
      type: (_) @name) @container.type

    (trait_item
      name: (type_identifier) @name) @container.trait

    (function_item
      name: (identifier) @name) @definition.function

    (struct_item
      name: (type_identifier) @name) @definition.struct

    (enum_item
      name: (type_identifier) @name) @definition.enum

    (trait_item
      name: (type_identifier) @name) @definition.trait

    (type_item
      name: (type_identifier) @name) @definition.type

    (const_item
      name: (identifier) @name) @definition.constant

    (macro_definition
      name: (identifier) @name) @definition.macro
    