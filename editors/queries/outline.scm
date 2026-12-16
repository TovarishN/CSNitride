; From github.com/zed-extensions/csharp, commit 268591cef0faf367018b5a410333b72a43ccd665,
; under the Apache License 2.0 (see LICENSE).
(class_declaration
  "class" @context
  name: (identifier) @name) @item

(constructor_declaration
  name: (identifier) @name) @item

(property_declaration
  type: (identifier)? @context
  type: (predefined_type)? @context
  name: (identifier) @name) @item

(field_declaration
  (variable_declaration) @context) @item

(method_declaration
  name: (identifier) @name
  parameters: (parameter_list) @context) @item

(enum_declaration
  "enum" @context
  name: (identifier) @name) @item

(namespace_declaration
  "namespace" @context
  name: (qualified_name) @name) @item

(interface_declaration
  "interface" @context
  name: (identifier) @name) @item
