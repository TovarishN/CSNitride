//! `parse|recover <project.nproj> <file>...`: one observation line per file,
//! as `csnitride` prints them.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [mode, project, files @ ..] = args.as_slice() else {
        return Err("usage: csnitride-baseline parse|recover <project.nproj> <file>...".into());
    };
    let prepared = nitride_prepare::prepare_project(std::path::Path::new(project))?;
    let loaded: &'static _ = Box::leak(Box::new(nitride_codegen::LoadedLanguage::load(
        &prepared.data.to_string(),
    )?));
    for file in files {
        let source = std::fs::read_to_string(file)?;
        let mut observation = match mode.as_str() {
            "parse" => nitride_cli::syntax_observe(loaded.language(), &source),
            "recover" => nitride_cli::recovery_observe(loaded.language(), &source),
            other => return Err(format!("unknown mode {other}").into()),
        };
        observation["path"] = file.clone().into();
        println!("{observation}");
    }
    Ok(())
}
