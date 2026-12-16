//! The C# 4 snapshot as loaded at run time, against the generated parser.
use nitride_core::*;
use std::path::Path;

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A runtime-built language is the generated static table, value for value,
/// and parses every sample to the same tree.
#[test]
fn runtime_matches_generated() {
    let manifest = root().join("languages/csharp4/project.json");
    let prepared = nitride_prepare::prepare_project_in(
        &manifest,
        &nitride_prepare::DiskProjectReader,
        &csnitride::NATIVES,
    )
    .unwrap();
    let loaded =
        nitride_codegen::LoadedLanguage::load_in(&prepared.data.to_string(), &csnitride::NATIVES)
            .unwrap();
    let (runtime, generated) = (loaded.language(), &csnitride::csharp4::LANGUAGE);
    assert_eq!(format!("{runtime:?}"), format!("{generated:?}"));
    for name in ["AttributeUsageAttribute", "Boolean"] {
        let path = root().join(format!("languages/csharp4/corpus/Mono2004/{name}.cs"));
        let text = std::fs::read_to_string(path).unwrap();
        let shape = |language: &Language<'_>| {
            let options = RecoveryOptions::default();
            let tree = parse_recovering(language, &text, Limits::default(), options).tree;
            let edges = |id| {
                let children = tree.children(id).iter();
                children
                    .map(|e| (tree.label(e).to_owned(), e.node))
                    .collect::<Vec<_>>()
            };
            let nodes = tree.nodes.iter().enumerate();
            nodes
                .map(|(id, n)| (n.rule, n.span, edges(id as u32)))
                .collect::<Vec<_>>()
        };
        assert_eq!(shape(runtime), shape(generated), "{name}");
    }
}

/// Every Pratt point is memoized, including points whose candidates begin
/// differently: alternatives that share a prefix of such points (C#'s
/// modifiers and type references) re-parse it from the memo.
#[test]
fn every_pratt_point_is_memoized() {
    let prepared = nitride_prepare::prepare_project_in(
        &root().join("languages/csharp4/project.json"),
        &nitride_prepare::DiskProjectReader,
        &csnitride::NATIVES,
    )
    .unwrap();
    let generated =
        nitride_codegen::generate_in(&prepared.data.to_string(), &csnitride::NATIVES).unwrap();
    assert!(generated.contains("memoize:true"));
    assert!(!generated.contains("memoize:false"));
}
