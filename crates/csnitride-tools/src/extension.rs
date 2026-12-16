//! `nitride extension` at the Nitride commit this repository pins.
fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match nitride_extension::run(&args) {
        Ok(folders) => {
            for folder in folders {
                println!("{}", folder.display());
            }
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
