//! Embeds every C# version's project and grammars, and compiles the pinned
//! C# 4 snapshot's parser.
use std::fmt::Write;
use std::path::{Path, PathBuf};

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../languages");
    let suite = root.join("csharp");
    let record = suite.join("provenance.json");
    println!("cargo:rerun-if-changed={}", record.display());
    let provenance: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&record).unwrap()).unwrap();
    let profiles = provenance["profiles"].as_object().unwrap();
    let mut names: Vec<&String> = profiles.keys().collect();
    names.sort_by_key(|name| version(name));
    let projects = names.iter().map(|name| format!("{name}/{name}.nproj"));
    let grammars = provenance["files"].as_object().unwrap().keys().cloned();

    let mut code = String::from(
        "/// Every C# version, oldest first.\npub static BUILTINS: Builtins = Builtins {\n languages: &[\n",
    );
    for name in &names {
        let suffix = format!(".{}", name.to_lowercase());
        writeln!(
            code,
            "  BuiltinLanguage {{ name: {name:?}, project: \"{name}/{name}.nproj\", extensions: &[{suffix:?}] }},"
        )
        .unwrap();
    }
    code.push_str(" ],\n files: &[\n");
    for file in projects.chain(grammars) {
        let path = suite.join(&file).canonicalize().unwrap();
        println!("cargo:rerun-if-changed={}", path.display());
        writeln!(code, "  ({file:?}, include_str!({path:?})),").unwrap();
    }
    code.push_str(
        " ],\n versioned: Some((\".cs\", DEFAULT_VERSION)),\n outline: outline::RULES,\n};\n",
    );
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("builtins.rs"), code).unwrap();

    nitride::build::compile_project_in(
        root.join("csharp4/project.json"),
        "csharp4.rs",
        &csnitride_natives::NATIVES,
    )
    .unwrap_or_else(|e| panic!("{e}"));
}

/// `CSharp7_3` sorts as 7.3, and a variant (`CSharp1Safe`) after its version.
fn version(name: &str) -> (u32, u32, String) {
    let rest = name.strip_prefix("CSharp").unwrap();
    let digits = |text: &str| text.chars().take_while(char::is_ascii_digit).count();
    let (major, rest) = rest.split_at(digits(rest));
    let minor = rest.strip_prefix('_').unwrap_or_default();
    let minor = &minor[..digits(minor)];
    (
        major.parse().unwrap(),
        minor.parse().unwrap_or(0),
        rest.to_owned(),
    )
}
