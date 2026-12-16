//! C# for Nitride: CSNitrogen's grammars, the functions they name, and the
//! language server's built-in languages.
use nitride_lsp::{BuiltinLanguage, Builtins};
use nitride_prepare::{DiskProjectReader, ProjectReader};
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

/// The project `language` names, and what reads it: a C# version, or the path
/// of a project whose grammars may name the C# functions.
fn project(language: &str) -> Result<(&Path, &'static dyn ProjectReader), String> {
    if let Some(version) = version(language) {
        return Ok((Path::new(version.project), &BUILTINS));
    }
    if Path::new(language).extension().is_none() {
        let versions: Vec<_> = BUILTINS.languages.iter().map(|l| l.name).collect();
        return Err(format!(
            "unknown C# version {language}; expected a project file or one of {}",
            versions.join(", ")
        ));
    }
    Ok((Path::new(language), &DiskProjectReader))
}

/// One observation per file, parsed as `language`: a C# version or a project's
/// path.
pub fn observe(language: &str, files: &[String], mode: Mode) -> Result<Vec<Value>, String> {
    let (project, reader) = project(language)?;
    match mode {
        Mode::Strict => nitride::observe::parse_project_in(project, files, reader, &NATIVES),
        Mode::Recover => nitride::observe::recover_project_in(project, files, reader, &NATIVES),
    }
}

/// The prepared grammar of a C# version or a project, as `nitride prepare`
/// prints it.
pub fn prepare(language: &str) -> Result<Value, String> {
    let (project, reader) = project(language)?;
    nitride_prepare::prepare_project_in(project, reader, &NATIVES)
        .map(|prepared| prepared.data)
        .map_err(|e| e.to_string())
}
