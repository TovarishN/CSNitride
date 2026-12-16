//! Nitride's profiler with the compiled C# 4 parser.
use nitride_cli::profile::{self, ProfileLanguage};

#[cfg(not(feature = "uninstrumented-profiler"))]
#[global_allocator]
static ALLOCATOR: profile::CountingSystem = profile::CountingSystem;

static LANGUAGES: &[ProfileLanguage] = &[ProfileLanguage {
    name: "csharp4",
    language: &csnitride::csharp4::LANGUAGE,
    lexers: &csnitride::csharp4::LEXERS,
    parser: &csnitride::csharp4::PARSER,
}];

fn main() -> std::process::ExitCode {
    profile::run(LANGUAGES)
}
