//! Shared workspace discovery for the language server and CLI.
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const CONFIGURATION: &str = "csnitride.json";
const MANIFEST: &str = "nitride.nproj";

#[derive(Debug)]
pub struct Workspace {
    pub root: PathBuf,
    pub manifest: PathBuf,
    pub project: PathBuf,
}

pub fn discover(directories: &[PathBuf]) -> io::Result<Option<Workspace>> {
    if let Some(configuration) = directories
        .iter()
        .flat_map(|directory| directory.ancestors())
        .map(|directory| directory.join(CONFIGURATION))
        .find(|path| path.is_file())
    {
        return explicit(&configuration).map(Some);
    }

    let mut manifests: Vec<_> = directories
        .iter()
        .filter_map(|directory| {
            directory
                .ancestors()
                .map(|directory| directory.join(MANIFEST))
                .find(|path| path.is_file())
        })
        .collect();
    manifests.sort_unstable();
    manifests.dedup();
    let manifest = match manifests.as_slice() {
        [] => return Ok(None),
        [manifest] => manifest,
        _ => return Err(selection_error("found more than one workspace manifest")),
    };

    let root = manifest.parent().unwrap();
    let Some(project) = single_project(root)? else {
        return Ok(None);
    };
    Ok(Some(Workspace {
        root: root.into(),
        manifest: manifest.clone(),
        project,
    }))
}

fn explicit(configuration: &Path) -> io::Result<Workspace> {
    let invalid = |message: &str| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}: {message}", configuration.display()),
        )
    };
    let text = fs::read_to_string(configuration)?;
    let fields = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}'))
        .map_err(|error| invalid(&error.to_string()))?;
    let fields = fields
        .as_object()
        .ok_or_else(|| invalid("expected a JSON object"))?;
    let root = configuration.parent().unwrap();
    let path = |name: &str| {
        fields
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .and_then(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty())
            .map(|value| root.join(value))
            .ok_or_else(|| invalid(&format!("expected a path in `{name}`")))
    };
    Ok(Workspace {
        root: root.into(),
        manifest: path("manifest")?,
        project: path("project")?,
    })
}

fn single_project(root: &Path) -> io::Result<Option<PathBuf>> {
    let mut pending = vec![root.to_path_buf()];
    let mut project = None;
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_dir() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !name.starts_with('.')
                    && !["bin", "obj", "target", "node_modules", "dist"]
                        .iter()
                        .any(|ignored| name.eq_ignore_ascii_case(ignored))
                {
                    pending.push(path);
                }
            } else if path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("csproj"))
                && path.is_file()
            {
                if project.is_some() {
                    return Err(selection_error(&format!(
                        "found more than one .csproj under {}",
                        root.display()
                    )));
                }
                project = Some(path);
            }
        }
    }
    Ok(project)
}

fn selection_error(message: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("{message}; add {CONFIGURATION} to select the manifest and project"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let root = std::env::temp_dir().join(format!(
                "csnitride-discovery-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&root).unwrap();
            Self(root)
        }

        fn write(&self, name: &str, text: &str) {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn discovers_one_project_from_a_child_directory() {
        let fixture = Fixture::new();
        fixture.write(MANIFEST, "");
        fixture.write("Project/App.csproj", "");
        fixture.write("Project/obj/Generated.csproj", "");
        fixture.write(".scratch/Another.csproj", "");
        let workspace = discover(&[fixture.0.join("Project"), fixture.0.clone()])
            .unwrap()
            .unwrap();
        assert_eq!(workspace.manifest, fixture.0.join(MANIFEST));
        assert_eq!(workspace.project, fixture.0.join("Project/App.csproj"));
    }

    #[test]
    fn requires_explicit_selection_for_multiple_projects_or_roots() {
        let fixture = Fixture::new();
        fixture.write("first/nitride.nproj", "");
        fixture.write("first/One.csproj", "");
        fixture.write("first/Two.csproj", "");
        fixture.write("second/nitride.nproj", "");
        fixture.write("second/Other.csproj", "");
        let first = fixture.0.join("first");
        let second = fixture.0.join("second");
        assert!(
            discover(std::slice::from_ref(&first))
                .unwrap_err()
                .to_string()
                .contains(CONFIGURATION)
        );
        assert!(
            discover(&[first.clone(), second.clone()])
                .unwrap_err()
                .to_string()
                .contains("more than one workspace manifest")
        );

        fixture.write(
            "first/csnitride.json",
            r#"{"Manifest":"Custom.nproj","Project":"Two.csproj"}"#,
        );
        let explicit = discover(&[second, first.clone()]).unwrap().unwrap();
        assert_eq!(explicit.manifest, first.join("Custom.nproj"));
        assert_eq!(explicit.project, first.join("Two.csproj"));
    }

    #[test]
    fn needs_both_inputs_for_implicit_selection() {
        let fixture = Fixture::new();
        fixture.write("Project.csproj", "");
        assert!(
            discover(std::slice::from_ref(&fixture.0))
                .unwrap()
                .is_none()
        );

        let fixture = Fixture::new();
        fixture.write(MANIFEST, "");
        assert!(
            discover(std::slice::from_ref(&fixture.0))
                .unwrap()
                .is_none()
        );
    }
}
