use nitride_core::*;
fn compare(language: &'static Language, source: &str) {
    let old = parse(language, source, Limits::default()).unwrap();
    let shared = parse_snapshot(
        language,
        source,
        Limits::default(),
        SnapshotMode::Strict(ParseOptions::default()),
    )
    .unwrap();
    let exported = shared.materialize().unwrap();
    assert_eq!(old.source, exported.source);
    assert_eq!(old.nodes.len(), exported.nodes.len());
    for (id, (a, b)) in old.nodes.iter().zip(&exported.nodes).enumerate() {
        assert_eq!((a.rule, a.span), (b.rule, b.span), "node {id}");
        let children = |tree: &SyntaxTree<'static>| {
            tree.children(id as u32)
                .iter()
                .map(|e| (tree.label(e), e.node))
                .collect::<Vec<_>>()
        };
        assert_eq!(children(&old), children(&exported));
    }
}
#[test]
fn shared_parsing_preserves_compact_trees() {
    compare(
        &csnitride::csharp4::LANGUAGE,
        "class C { int F() { return (((1+2)*(3+4))); } }",
    );
}
#[test]
fn memo_hit_reuses_root_without_descendant_copy() {
    let snapshot = parse_snapshot(
        &csnitride::csharp4::LANGUAGE,
        "class C { int F() { return (((1+2)*(3+4))); } }",
        Limits::default(),
        SnapshotMode::Strict(ParseOptions::default()),
    )
    .unwrap();
    assert!(snapshot.stats().memo_hits > 0);
    assert_eq!(snapshot.stats().memo_descendants_copied, 0);
    assert_eq!(snapshot.stats().winner_descendants_copied, 0);
}

#[test]
fn shared_parser_matches_entire_frozen_csharp_corpus() {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("../../../fixtures/csharp4-reference.json")).unwrap();
    for case in cases.as_array().unwrap() {
        let source = case["source"].as_str().unwrap();
        let old = parse(&csnitride::csharp4::LANGUAGE, source, Limits::default());
        let shared = parse_snapshot(
            &csnitride::csharp4::LANGUAGE,
            source,
            Limits::default(),
            SnapshotMode::Strict(ParseOptions::default()),
        );
        match (old, shared) {
            (Ok(_), Ok(_)) => compare(&csnitride::csharp4::LANGUAGE, source),
            (Err(old), Err(shared)) => assert_eq!(old, shared, "{}", case["name"]),
            _ => panic!("acceptance mismatch: {}", case["name"]),
        }
    }
}
#[test]
fn shared_parser_preserves_all_parse_modes() {
    let language = &csnitride::csharp4::LANGUAGE;
    let source = "class Abcdef { int ghijkl; }";
    for bits in 0..8 {
        let options = ParseOptions {
            strict_comments: bits & 1 != 0,
            token_children: bits & 2 != 0,
            alias_nodes: bits & 4 != 0,
            conditional_symbols: &[],
        };
        let old = parse_with_options(language, source, Limits::default(), options).unwrap();
        let snapshot = parse_snapshot(
            language,
            source,
            Limits::default(),
            SnapshotMode::Strict(options),
        )
        .unwrap();
        let flat = snapshot.materialize().unwrap();
        let normalize = |tree: SyntaxTree| {
            tree.nodes
                .into_iter()
                .map(|n| (n.rule, n.span, n.child_count))
                .collect::<Vec<_>>()
        };
        assert_eq!(normalize(old), normalize(flat), "mode {bits}");
    }
}
