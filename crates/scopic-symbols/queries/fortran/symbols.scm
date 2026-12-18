; ScOpic symbols for Fortran (§7.3). Case-insensitive; containers are modules,
; submodules and programs. Type-bound procedures are added in post-processing.
(module (module_statement (name) @name)) @container.module @definition.module
(submodule (submodule_statement (name) @name)) @container.module @definition.module
(program (program_statement (name) @name)) @container.module @definition.program

(subroutine (subroutine_statement name: (name) @name)) @definition.subroutine
(function (function_statement name: (name) @name)) @definition.function
(module_procedure (module_procedure_statement name: (name) @name)) @definition.subroutine

(derived_type_definition (derived_type_statement (type_name) @name)) @definition.type
