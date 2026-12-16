; From github.com/zed-extensions/csharp, commit 268591cef0faf367018b5a410333b72a43ccd665,
; under the Apache License 2.0 (see LICENSE).
; Join up all the comments
(comment)+ @comment.around

; Standard methods
(method_declaration
  body: (_
    "{"
    (_)* @function.inside
    "}")) @function.around

; Standard classes
(class_declaration
  body: (_
    "{"
    (_)* @class.inside
    "}")) @class.around

; Interface declarations
(method_declaration) @function.around

; Lambda expressions
(lambda_expression
  body: (_
    "{"?
    (_)* @function.inside
    "}"?)) @function.around
