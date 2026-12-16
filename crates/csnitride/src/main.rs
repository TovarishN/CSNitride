use csnitride::Mode;
use std::process::ExitCode;

const USAGE: &str = "usage: csnitride parse <version|project.nproj> <file>... | recover <version|project.nproj> <file>... | prepare <version|project.nproj> [--output <file>] | lsp | --version";

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

/// Whether every file was accepted.
fn run() -> Result<bool, Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [command] if command == "lsp" => {
            nitride_lsp::serve(
                std::io::BufReader::new(std::io::stdin()),
                std::io::stdout().lock(),
                nitride_lsp::ServeOptions {
                    natives: csnitride::NATIVES,
                    builtins: Some(&csnitride::BUILTINS),
                    ..Default::default()
                },
            )?;
            Ok(true)
        }
        [flag] if flag == "--version" => {
            println!("CSNitride {}", env!("CARGO_PKG_VERSION"));
            Ok(true)
        }
        [command, language] if command == "prepare" => {
            println!("{}", csnitride::prepare(language)?.data);
            Ok(true)
        }
        [command, language, flag, output] if command == "prepare" && flag == "--output" => {
            let prepared = csnitride::prepare(language)?;
            nitride_prepare::write_prepared(&prepared, output.as_ref())?;
            Ok(true)
        }
        [command, language, files @ ..] if !files.is_empty() => {
            let mode = match command.as_str() {
                "parse" => Mode::Strict,
                "recover" => Mode::Recover,
                _ => return Err(USAGE.into()),
            };
            let mut accepted = true;
            for observation in csnitride::observe(language, files, mode)? {
                accepted &= observation["ok"] == true;
                println!("{observation}");
            }
            Ok(accepted)
        }
        _ => Err(USAGE.into()),
    }
}
