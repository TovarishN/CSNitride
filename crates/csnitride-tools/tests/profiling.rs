#![cfg(not(feature = "uninstrumented-profiler"))]
use serde_json::Value;

#[test]
fn snapshot_profile_keeps_export_out_of_parse_measurement() {
    let path = std::env::temp_dir().join(format!("nitride-snapshot-{}.cs", std::process::id()));
    std::fs::write(&path, "class C { int A(){return 123;} }").unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_csnitride-profile"))
        .args(["--snapshot", "csharp4", path.to_str().unwrap()])
        .output()
        .unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["storage"]["representation"], "shared");
    assert_eq!(report["stats"]["export_nodes_copied"], 0);
    assert_eq!(
        report["storage"]["physical_retained_bytes"],
        report["parse"]["retained_bytes"]
    );
    assert!(report["parse"]["retained_bytes"].as_u64().unwrap() > 0);
}

#[test]
fn recovered_snapshot_storage_matches_allocator() {
    let path = std::env::temp_dir().join(format!(
        "nitride-snapshot-recover-{}.cs",
        std::process::id()
    ));
    std::fs::write(&path, "class C { int A(){ return 1 } }").unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_csnitride-profile"))
        .args(["--snapshot-recover", "csharp4", path.to_str().unwrap()])
        .output()
        .unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["storage"]["physical_retained_bytes"],
        report["parse"]["retained_bytes"]
    );
    assert_eq!(report["stats"]["full_parse_fallbacks"], 0);
    assert_eq!(report["stats"]["memo_descendants_copied"], 0);
}
#[test]
fn profiler_edits_measure_reuse_and_shared_reader_storage() {
    let prefix = std::env::temp_dir().join(format!("nitride-edits-{}", std::process::id()));
    let source = prefix.with_extension("cs");
    let edits = prefix.with_extension("json");
    let text = "class C { int A(){ return 111; } int B(){ return 222; } }";
    let at = text.find("111").unwrap();
    std::fs::write(&source, text).unwrap();
    std::fs::write(
        &edits,
        serde_json::json!({"retain":8,"edits":[{"range":[at,at+3],"replacement":"1111"}]})
            .to_string(),
    )
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_csnitride-profile"))
        .args([
            "--edits",
            "csharp4",
            source.to_str().unwrap(),
            edits.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    std::fs::remove_file(source).unwrap();
    std::fs::remove_file(edits).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let first = &report["edits"][0];
    assert!(
        first["snapshot"]["stats"]["reused_subtrees"]
            .as_u64()
            .unwrap()
            > 0
    );
    assert_eq!(first["snapshot"]["stats"]["source_bytes_copied"], 4);
    assert!(
        first["shared_reader_bytes"].as_u64().unwrap()
            < first["logical_reader_bytes"].as_u64().unwrap()
    );
}

#[test]
fn dropping_csharp_snapshot_excludes_spill_thread_runtime_storage() {
    // This grammar spills to a parser thread in musl debug builds. Runtime
    // storage that outlives that thread must not be charged to the snapshot.
    check_snapshot_drop("csharp4", "class C { int A(){return 123;} }");
}

fn check_snapshot_drop(language: &str, text: &str) {
    let source = std::env::temp_dir().join(format!(
        "nitride-drop-{}-{language}.txt",
        std::process::id()
    ));
    std::fs::write(&source, text).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_csnitride-profile"))
        .args(["--snapshot-drop", language, source.to_str().unwrap()])
        .output()
        .unwrap();
    std::fs::remove_file(source).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["lifecycle"]["net_retained_bytes"], 0);
    assert!(result["lifecycle"]["peak_bytes"].as_u64().unwrap() > 0);
}
