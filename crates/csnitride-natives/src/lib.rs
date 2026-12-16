//! The functions CSNitrogen's C# grammars name, and the `csharpN`
//! preprocessing policies. A program passes [`NATIVES`] to Nitride.
pub mod preprocess;
pub mod scan;

use nitride_core::natives::{NativeBoundary, NativeScan, Natives, Preprocessor};

macro_rules! scans {
    ($($name:literal => $find:ident,)*) => {
        &[$(NativeScan {
            name: concat!("CSNitrogen.Syntax.", $name),
            path: concat!("csnitride_natives::scan::", stringify!($find)),
            find: scan::$find,
        },)*]
    };
}

macro_rules! versions {
    ($($policy:ident = $major:literal,)*) => {
        $(
            pub static $policy: Preprocessor = Preprocessor {
                name: concat!("csharp", $major),
                path: concat!("csnitride_natives::", stringify!($policy)),
                run: |source, symbols| preprocess::preprocess(source, $major, symbols),
            };
        )*
        /// Every C# version's policy, in order.
        static TRIVIA: &[&Preprocessor] = &[$(&$policy,)*];
    };
}

versions! {
    CSHARP1 = 1,
    CSHARP2 = 2,
    CSHARP3 = 3,
    CSHARP4 = 4,
    CSHARP5 = 5,
    CSHARP6 = 6,
    CSHARP7 = 7,
    CSHARP8 = 8,
    CSHARP9 = 9,
    CSHARP10 = 10,
    CSHARP11 = 11,
    CSHARP12 = 12,
    CSHARP13 = 13,
    CSHARP14 = 14,
    CSHARP15 = 15,
}

/// Everything CSNitrogen's grammars need from the host.
pub const NATIVES: Natives = Natives {
    scans: scans! {
        "LambdaBoundary.FindArrow" => lambda_arrow,
        "DeclarationBoundary.FindTypeKeyword" => type_keyword,
        "DeclarationBoundary.FindAsyncModifier" => async_modifier,
        "DeclarationBoundary.FindFixedKeyword" => fixed_keyword,
        "LocalFunctionBoundary.FindLocalFunctionName" => local_function_name,
        "LocalFunctionBoundary.FindVariableName" => variable_name,
        "ParameterBoundary.FindParamsKeyword" => params_keyword,
        "CaseLabelBoundary.FindConstantNameLabel" => constant_case_label,
        "PatternBoundary.FindPatternCombinator" => pattern_combinator,
        "DeclarationBoundary.FindClassKeyword" => class_keyword,
        "DeclarationBoundary.FindStructKeyword" => struct_keyword,
        "DeclarationBoundary.FindInterfaceKeyword" => interface_keyword,
        "DeclarationBoundary.FindEnumKeyword" => enum_keyword,
        "DeclarationBoundary.FindDelegateKeyword" => delegate_keyword,
        "DeclarationBoundary.FindRecordKeyword" => record_keyword,
        "DeclarationBoundary.FindUnionKeyword" => union_keyword,
    },
    boundaries: &[NativeBoundary {
        name: "CSNitrogen.Syntax.InterpolatedStringBoundary.FindHoleEnd",
        path: "csnitride_natives::scan::hole_end",
        find: scan::hole_end,
    }],
    trivia: TRIVIA,
};
