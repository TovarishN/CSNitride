//! What an editor's outline lists: the grammars have no `declares` clauses.
use nitride_lsp::OutlineRule;

const fn rule(rule: &'static str, name: &'static [&'static str], kind: u32) -> OutlineRule {
    OutlineRule { rule, name, kind }
}

/// Each declaration, the fields that lead to its name, and its LSP
/// `SymbolKind`. Languages ignore the rules they do not have. Operators and
/// interface indexers are missing: no node holds their name.
pub static RULES: &[OutlineRule] = &[
    rule("CSharp.CompilationUnits.NamespaceDeclaration", &["Name"], 3),
    rule(
        "CSharp.FileScopedNamespaces.FileScopedNamespaceDeclaration",
        &["Name"],
        3,
    ),
    rule("CSharp.Declarations.ClassDeclaration", &["Name"], 5),
    rule("CSharp.RecordDeclarations.RecordDeclaration", &["Name"], 5),
    rule("CSharp.Declarations.StructDeclaration", &["Name"], 23),
    rule("CSharp.UnionDeclarations.UnionDeclaration", &["Name"], 23),
    rule("CSharp.Declarations.InterfaceDeclaration", &["Name"], 11),
    rule("CSharp.Declarations.EnumDeclaration", &["Name"], 10),
    rule(
        "CSharp.EnumBaseTypeNames.NamedBaseEnumDeclaration",
        &["Name"],
        10,
    ),
    rule("CSharp.Declarations.EnumMember", &["Name"], 22),
    rule("CSharp.Declarations.DelegateDeclaration", &["Name"], 12),
    rule("CSharp.Declarations.ConstructorDeclaration", &["Name"], 9),
    rule("CSharp.Declarations.DestructorDeclaration", &["Name"], 9),
    rule("CSharp.Declarations.MethodDeclaration", &["Name"], 6),
    rule("CSharp.Declarations.InterfaceMethod", &["Name"], 6),
    rule("CSharp.Declarations.ConversionDeclaration", &["Type"], 25),
    rule("CSharp.Declarations.PropertyDeclaration", &["Name"], 7),
    rule("CSharp.Declarations.InterfaceProperty", &["Name"], 7),
    rule(
        "CSharp.ExpressionBodies.ExpressionBodiedProperty",
        &["Name"],
        7,
    ),
    rule("CSharp.Declarations.IndexerDeclaration", &["Name"], 7),
    rule(
        "CSharp.ExpressionBodies.ExpressionBodiedIndexer",
        &["Name"],
        7,
    ),
    rule(
        "CSharp.Declarations.EventPropertyDeclaration",
        &["Name"],
        24,
    ),
    rule("CSharp.Declarations.InterfaceEvent", &["Name"], 24),
    rule(
        "CSharp.Declarations.EventFieldDeclaration",
        &["Variables", "Variables", "Name"],
        24,
    ),
    rule(
        "CSharp.Declarations.FieldDeclaration",
        &["Value", "Variables", "Name"],
        8,
    ),
    rule(
        "CSharp.Declarations.ConstantMember",
        &["Value", "Variables", "Name"],
        14,
    ),
    rule("CSharp.FixedBuffers.FixedBufferDeclarator", &["Name"], 8),
    rule(
        "CSharp.LocalFunctions.SynchronousLocalFunction",
        &["Header", "Name"],
        12,
    ),
    rule(
        "CSharp.AsyncLocalFunctions.AsynchronousLocalFunction",
        &["Header", "Name"],
        12,
    ),
    rule(
        "CSharp.ExternLocalFunctions.ExternLocalFunction",
        &["Header", "Name"],
        12,
    ),
];
