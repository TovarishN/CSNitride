//! Select the Roslyn host for workspaces that declare C# syntax rewrites.
use serde_json::Value;
use std::io::{self, BufRead, BufReader, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CONFIGURATION: &str = "csnitride.json";
const HOST: &str = "CSNitride.Roslyn.dll";

pub fn syntax_server(input: impl BufRead + Send + 'static) -> io::Result<()> {
    nitride_lsp::serve(
        input,
        io::stdout().lock(),
        nitride_lsp::ServeOptions {
            natives: csnitride::NATIVES,
            builtins: Some(&csnitride::BUILTINS),
            ..Default::default()
        },
    )
}

pub fn serve() -> Result<bool, Box<dyn std::error::Error>> {
    let mut input = BufReader::new(io::stdin());
    let Some((frame, initialize)) = first_message(&mut input)? else {
        return Ok(true);
    };
    let params = &initialize["params"];
    let folders = params["workspaceFolders"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|folder| &folder["uri"]);
    let configuration = folders
        .chain(std::iter::once(&params["rootUri"]))
        .filter_map(Value::as_str)
        .filter_map(file_uri)
        .find_map(|folder| configuration_at(&folder));

    // Replay the initialize message to the selected server, including any
    // subsequent bytes already buffered when reading the headers.
    let replay = Cursor::new(frame).chain(input);
    let Some(configuration) = configuration else {
        syntax_server(replay)?;
        return Ok(true);
    };
    let mut host = host_command("serve", &configuration)?;
    if let Some(trace) = std::env::var_os("CSNITRIDE_TRACE") {
        host.arg(trace);
    }
    let mut child = host.stdin(Stdio::piped()).spawn()?;
    let mut stdin = child.stdin.take().expect("piped host stdin");
    std::thread::spawn(move || {
        let _ = io::copy(&mut BufReader::new(replay), &mut stdin).and_then(|_| stdin.flush());
    });
    Ok(child.wait()?.success())
}

pub fn build(options: &[String]) -> Result<bool, Box<dyn std::error::Error>> {
    let configuration = configuration_at(&std::env::current_dir()?)
        .ok_or("could not find csnitride.json in this directory or its parents")?;
    Ok(host_command("build", &configuration)?
        .args(options)
        .status()?
        .success())
}

fn host_command(action: &str, configuration: &Path) -> io::Result<Command> {
    let executable = std::env::current_exe()?;
    let default = executable.with_file_name("roslyn").join(HOST);
    let host = std::env::var_os("CSNITRIDE_ROSLYN_HOST").map_or(default, PathBuf::from);
    if !host.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("CSNitride's Roslyn host is missing at {}", host.display()),
        ));
    }
    let mut command = Command::new("dotnet");
    command
        .arg(host)
        .arg(action)
        .arg(configuration)
        .arg(executable);
    Ok(command)
}

fn configuration_at(directory: &Path) -> Option<PathBuf> {
    directory
        .ancestors()
        .map(|dir| dir.join(CONFIGURATION))
        .find(|path| path.is_file())
}

fn first_message(input: &mut impl BufRead) -> io::Result<Option<(Vec<u8>, Value)>> {
    let mut frame = Vec::new();
    let mut length = None;
    loop {
        let start = frame.len();
        if input.read_until(b'\n', &mut frame)? == 0 {
            return Ok(None);
        }
        let line = String::from_utf8_lossy(&frame[start..]);
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("Content-Length") {
                length = value.trim().parse::<usize>().ok();
            }
        }
    }
    let length = length
        .filter(|n| *n <= 16 * 1024 * 1024)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid LSP message length"))?;
    let header = frame.len();
    frame.resize(header + length, 0);
    input.read_exact(&mut frame[header..])?;
    let message = serde_json::from_slice(&frame[header..])?;
    Ok(Some((frame, message)))
}

fn file_uri(uri: &str) -> Option<PathBuf> {
    let path = uri.strip_prefix("file://")?;
    let path = path.strip_prefix("localhost").unwrap_or(path);
    if !path.starts_with('/') {
        return None;
    }
    let mut bytes = path.bytes();
    let mut decoded = Vec::with_capacity(path.len());
    while let Some(byte) = bytes.next() {
        decoded.push(if byte == b'%' {
            let pair = [bytes.next()?, bytes.next()?];
            u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()?
        } else {
            byte
        });
    }
    let decoded = String::from_utf8(decoded).ok()?;
    if cfg!(windows) && decoded.as_bytes().get(2) == Some(&b':') && decoded.starts_with('/') {
        return Some(PathBuf::from(&decoded[1..]));
    }
    Some(PathBuf::from(decoded))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_the_initialize_frame() {
        let body = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
        let frame = format!("Content-Length: {}\r\n\r\n{body}", body.len());
        let messages = format!("{frame}following message");
        let mut reader = Cursor::new(messages.as_bytes());
        let (replay, message) = first_message(&mut reader).unwrap().unwrap();
        assert_eq!(replay, frame.as_bytes());
        assert_eq!(message["method"], "initialize");
        assert_eq!(&messages[reader.position() as usize..], "following message");
    }

    #[test]
    fn decodes_workspace_paths() {
        let path = file_uri("file:///workspace/a%20space/%C3%A9").unwrap();
        assert!(path.ends_with(Path::new("a space").join("é")));
        assert!(file_uri("file:///workspace/%Z0").is_none());
        assert!(file_uri("https://example.com/").is_none());
    }
}
