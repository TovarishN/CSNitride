use nitride_core::*;

fn recover(language: &'static Language<'static>, source: &str) -> RecoveredParse<'static> {
    parse_recovering(
        language,
        source,
        Limits::default(),
        RecoveryOptions::default(),
    )
}

fn shape(tree: &SyntaxTree<'static>, root: u32) -> Vec<(u16, [u32; 2], &'static str)> {
    let base = tree.nodes[root as usize].span[0];
    let mut pending = vec![(root, "")];
    let mut result = vec![];
    while let Some((id, label)) = pending.pop() {
        let n = tree.nodes[id as usize];
        result.push((n.rule, [n.span[0] - base, n.span[1] - base], label));
        pending.extend(
            tree.children(id)
                .iter()
                .rev()
                .map(|e| (e.node, tree.label(e))),
        );
    }
    result
}

#[test]
fn csharp_missing_semicolon_preserves_next_method() {
    let language = &csnitride::csharp4::LANGUAGE;
    let valid = "class C { int A() { return 1; } int B() { return 2; } }";
    let damaged = "class C { int A() { return 1 } int B() { return 2; } }";
    let strict = parse(language, valid, Limits::default()).unwrap();
    let parsed = recover(language, damaged);
    let return_type = parsed
        .tree
        .nodes
        .iter()
        .find(|n| {
            language.rules[n.rule as usize]
                .name
                .ends_with(".BuiltinTypeName")
                && n.span[0] == 10
        })
        .unwrap();
    assert_eq!(
        return_type.span,
        [10, 13],
        "a failed postfix probe must roll back trailing trivia"
    );
    assert_eq!(
        parsed.diagnostics.len(),
        1,
        "{:?}, {:?}",
        parsed.diagnostics,
        parsed.stats
    );
    assert_eq!(parsed.stats.fallback_count, 0, "{:?}", parsed.diagnostics);
    let method = |tree: &SyntaxTree| {
        tree.nodes
            .iter()
            .enumerate()
            .find(|(_, n)| {
                language.rules[n.rule as usize]
                    .name
                    .ends_with(".MethodDeclaration")
                    && tree.source[n.span[0] as usize..n.span[1] as usize].starts_with("int B")
            })
            .map(|(id, _)| id as u32)
            .unwrap()
    };
    assert_eq!(
        shape(&strict, method(&strict)),
        shape(&parsed.tree, method(&parsed.tree))
    );
}

#[test]
fn valid_csharp_recovery_keeps_every_strict_node() {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("../../../fixtures/csharp4-reference.json")).unwrap();
    for case in cases
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["observation"]["ok"] == true)
    {
        let source = case["source"].as_str().unwrap();
        let strict = parse(&csnitride::csharp4::LANGUAGE, source, Limits::default()).unwrap();
        let parsed = recover(&csnitride::csharp4::LANGUAGE, source);
        assert!(
            parsed.diagnostics.is_empty(),
            "{}: {:?}",
            case["name"],
            parsed.diagnostics
        );
        assert!(parsed.tree.recovery().is_none());
        assert_eq!(
            shape(&strict, strict.root),
            shape(&parsed.tree, parsed.tree.root),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn truncated_file_keeps_completed_members_when_local_cost_is_exhausted() {
    let language = &csnitride::csharp4::LANGUAGE;
    let source = "class C { int A() { return 1; } int B() { return 2;";
    let parsed = parse_recovering(
        language,
        source,
        Limits::default(),
        RecoveryOptions {
            max_local_cost: 1,
            ..RecoveryOptions::default()
        },
    );
    assert!(!parsed.diagnostics.is_empty());
    assert!(
        parsed
            .tree
            .nodes
            .iter()
            .any(|n| language.rules[n.rule as usize]
                .name
                .ends_with(".MethodDeclaration")
                && &source[n.span[0] as usize..n.span[1] as usize] == "int A() { return 1; }"),
        "{:?}",
        parsed.diagnostics
    );
}

#[test]
#[ignore = "release-mode recovery work scaling"]
fn recovery_work_stays_linear_on_large_files_with_dense_errors() {
    let language = &csnitride::csharp4::LANGUAGE;
    let build = |bytes: usize| {
        let mut source = String::new();
        let mut index = 0;
        while source.len() < bytes {
            source.push_str(if index % 17 == 0 {
                "class C { int M() { return 1 } }\n"
            } else {
                "class C { int M() { return 1; } }\n"
            });
            index += 1;
        }
        source
    };
    let (small, large) = (build(256 * 1024), build(4 * 1024 * 1024));
    let a = recover(language, &small);
    let b = recover(language, &large);
    assert_eq!(a.stats.fallback_count, 0);
    assert_eq!(b.stats.fallback_count, 0);
    assert!(
        (b.stats.work as f64 / large.len() as f64)
            <= 2.0 * (a.stats.work as f64 / small.len() as f64),
        "{:?} {:?}",
        a.stats,
        b.stats
    );
}

#[test]
fn missing_condition_closer_does_not_reinterpret_earlier_declarations() {
    let source = "class C { static int Main() { var v = new { Foo = \"Bar\" }; if (v.Foo != \"Bar\" return 1; return 0; } }";
    let parsed = recover(&csnitride::csharp4::LANGUAGE, source);
    assert_eq!(parsed.diagnostics.len(), 1, "{:?}", parsed.diagnostics);
    assert_eq!(parsed.stats.fallback_count, 0);
    assert_eq!(
        parsed.tree.recovery().unwrap().repairs,
        vec![Repair::Missing {
            expected: Expected::Literal(")"),
            at: source.find("return 1").unwrap() as u32,
        }]
    );
}

#[test]
fn truncated_query_keeps_every_completed_earlier_member_and_statement() {
    let case: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/recovery/truncated-query.json"
    ))
    .unwrap();
    let language = &csnitride::csharp4::LANGUAGE;
    let original = case["original"].as_str().unwrap();
    let source = case["damaged"].as_str().unwrap();
    let before = parse(language, original, Limits::default()).unwrap();
    let after = recover(language, source);
    for (id, n) in before.nodes.iter().enumerate().filter(|(_, n)| {
        let name = language.rules[n.rule as usize].name;
        n.span[1] as usize <= source.len()
            && (name.ends_with(".MemberDeclaration") || name.ends_with(".StandardStatement"))
    }) {
        let found = after
            .tree
            .nodes
            .iter()
            .enumerate()
            .find(|(_, a)| a.rule == n.rule && a.span == n.span);
        assert!(
            found.is_some(),
            "lost {} {:?}: {:?}",
            language.rules[n.rule as usize].name,
            n.span,
            after.diagnostics
        );
        assert_eq!(
            shape(&before, id as u32),
            shape(&after.tree, found.unwrap().0 as u32)
        );
    }
}

#[test]
fn broken_optional_else_reopens_its_strict_prefix() {
    let source = "namespace N { class C { int F(int x) { if (x > 0) { return 1; } else { for (int i = 0; i < x; i++) { x += i; } return x } } int G() { return 2; } } }";
    let parsed = recover(&csnitride::csharp4::LANGUAGE, source);
    assert_eq!(
        parsed.tree.recovery().unwrap().repairs,
        vec![Repair::Missing {
            expected: Expected::Literal(";"),
            at: source.find("x }").unwrap() as u32 + 2,
        }],
        "{:?}",
        parsed.diagnostics
    );
}

#[test]
fn deep_damage_on_a_small_thread_retains_every_byte() {
    std::thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(|| {
            let source = format!(
                "class C {{ void M() {{ {}return 1{} }} }}",
                "{".repeat(1000),
                "}".repeat(1000)
            );
            let parsed = recover(&csnitride::csharp4::LANGUAGE, &source);
            assert!(!parsed.diagnostics.is_empty());
            let mut at = 0;
            for part in &parsed.tree.recovery().unwrap().coverage {
                assert_eq!(part.span[0], at);
                assert!(
                    source
                        .get(part.span[0] as usize..part.span[1] as usize)
                        .is_some()
                );
                at = part.span[1];
            }
            assert_eq!(at as usize, source.len());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn junk_between_nested_closers_preserves_the_inner_statement() {
    let source = format!(
        "class C {{ void M() {{ {}M(); {}@ {} }} }}",
        "{ ".repeat(64),
        "} ".repeat(48),
        "} ".repeat(16)
    );
    let parsed = recover(&csnitride::csharp4::LANGUAGE, &source);
    assert_eq!(parsed.stats.fallback_count, 0, "{:?}", parsed.diagnostics);
    assert_eq!(
        parsed.tree.recovery().unwrap().repairs,
        vec![Repair::Skipped {
            span: [
                source.find('@').unwrap() as u32,
                source.find('@').unwrap() as u32 + 1
            ],
        }]
    );
    assert!(
        parsed
            .tree
            .nodes
            .iter()
            .any(|n| source[n.span[0] as usize..n.span[1] as usize] == *"M();")
    );
}

#[test]
fn frozen_reviewed_errors_are_local_complete_and_deterministic() {
    let manifest: serde_json::Value =
        serde_json::from_str(include_str!("../../../fixtures/recovery/adversarial.json")).unwrap();
    for case in manifest["variants"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["group"] == "reviewed")
    {
        let profile = case["baseline"].as_str().unwrap();
        let source = case["source"].as_str().unwrap();
        let language = &csnitride::csharp4::LANGUAGE;
        let mut first = nitride::observe::recovery_observe(language, source);
        let mut second = nitride::observe::recovery_observe(language, source);
        first.as_object_mut().unwrap().remove("parse_ns");
        second.as_object_mut().unwrap().remove("parse_ns");
        assert_eq!(first, second, "{profile}");
        assert_eq!(
            first["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|d| d["category"] == "syntax")
                .count(),
            1,
            "{profile}: {}",
            first["diagnostics"]
        );
        let mut at = 0;
        for part in first["coverage"].as_array().unwrap() {
            let start = part["span"][0].as_u64().unwrap() as usize;
            let end = part["span"][1].as_u64().unwrap() as usize;
            assert_eq!(start, at);
            assert!(source.get(start..end).is_some());
            at = end;
        }
        assert_eq!(at, source.len(), "{profile}");
        let nodes = first["nodes"].as_array().unwrap();
        let mut seen = std::collections::HashSet::new();
        let mut pending = vec![first["root"].as_u64().unwrap() as usize];
        while let Some(id) = pending.pop() {
            assert!(seen.insert(id), "shared node in {profile}");
            pending.extend(
                nodes[id]["children"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| e["node"].as_u64().unwrap() as usize),
            );
        }
        assert_eq!(seen.len(), nodes.len(), "detached nodes in {profile}");
    }
}
