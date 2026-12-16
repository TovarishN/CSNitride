//! C# for Nitride: CSNitrogen's grammars, the functions they name, and the
//! language server's built-in languages.
use nitride_lsp::{BuiltinLanguage, Builtins};
use nitride_prepare::DiskProjectReader;
use serde_json::Value;
use std::path::Path;

mod outline;

pub use csnitride_natives::NATIVES;

/// The version `.cs` files are read as unless the client names another.
pub const DEFAULT_VERSION: &str = "CSharp14";

include!(concat!(env!("OUT_DIR"), "/builtins.rs"));

/// The older C# 4 snapshot benchmarks and reference fixtures pin, compiled.
pub mod csharp4 {
    include!(concat!(env!("OUT_DIR"), "/csharp4.rs"));
}

/// The C# version `name` names: `CSharp14`, `csharp14`, `14` or, for 7.3,
/// `7.3` or `7_3`.
pub fn version(name: &str) -> Option<&'static BuiltinLanguage> {
    let name = name.to_lowercase().replace('.', "_");
    let name = name.strip_prefix("csharp").unwrap_or(&name);
    BUILTINS
        .languages
        .iter()
        .find(|l| l.name.to_lowercase().strip_prefix("csharp") == Some(name))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Strict,
    Recover,
}

/// One observation per file, parsed as `language`: a C# version, or the path
/// of a project whose grammars may name the C# functions.
pub fn observe(language: &str, files: &[String], mode: Mode) -> Result<Vec<Value>, String> {
    let run = match mode {
        Mode::Strict => nitride::observe::parse_project_in,
        Mode::Recover => nitride::observe::recover_project_in,
    };
    if let Some(version) = version(language) {
        return run(Path::new(version.project), files, &BUILTINS, &NATIVES);
    }
    if Path::new(language).extension().is_none() {
        let versions: Vec<_> = BUILTINS.languages.iter().map(|l| l.name).collect();
        return Err(format!(
            "unknown C# version {language}; expected a project file or one of {}",
            versions.join(", ")
        ));
    }
    run(Path::new(language), files, &DiskProjectReader, &NATIVES)
}
