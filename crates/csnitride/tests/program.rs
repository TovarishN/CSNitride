//! The real `csnitride` program.
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::process::{Command, Stdio};

fn frame(message: Value) -> Vec<u8> {
    let body = message.to_string();
    format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

fn unframe(mut bytes: &[u8]) -> Vec<Value> {
    let mut messages = Vec::new();
    while let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
        let header = std::str::from_utf8(&bytes[..end]).unwrap();
        let length: usize = header["Content-Length: ".len()..].trim().parse().unwrap();
        messages.push(serde_json::from_slice(&bytes[end + 4..end + 4 + length]).unwrap());
        bytes = &bytes[end + 4 + length..];
    }
    messages
}

/// What the server sends after opening `text` as `/nowhere/File.cs`, a folder
/// that does not exist, and asking for its outline.
fn serve(options: Value, text: &str) -> Vec<Value> {
    let uri = "file:///nowhere/File.cs";
    let mut input = Vec::new();
    for message in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":null,"rootUri":null,"capabilities":{},"initializationOptions":options}}),
        json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"csharp","version":1,"text":text}}}),
        json!({"jsonrpc":"2.0","id":2,"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":uri}}}),
        json!({"jsonrpc":"2.0","id":3,"method":"shutdown"}),
        json!({"jsonrpc":"2.0","method":"exit"}),
    ] {
        input.extend(frame(message));
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_csnitride"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&input).unwrap();
    let mut output = Vec::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_end(&mut output)
        .unwrap();
    assert!(child.wait().unwrap().success());
    unframe(&output)
}

fn diagnostics(messages: &[Value]) -> Vec<Value> {
    messages
        .iter()
        .rfind(|m| m["method"] == "textDocument/publishDiagnostics")
        .expect("published diagnostics")["params"]["diagnostics"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn the_server_parses_cs_as_csharp14() {
    let valid = serve(
        json!({}),
        "record R(int A);\nclass C { void M() { int x = 1; } }\n",
    );
    assert_eq!(diagnostics(&valid), Vec::<Value>::new());
    let damaged = serve(
        json!({}),
        "record R(int A);\nclass C { void M() { int x = 1 } }\n",
    );
    let found = diagnostics(&damaged);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["range"]["start"]["line"], 1, "{found:?}");
    // The outline survives the error.
    assert_eq!(outline(&damaged), ["R", "C/M"]);
}

#[test]
fn the_server_parses_the_chosen_version() {
    let generic = "class C<T> { }\n";
    assert!(diagnostics(&serve(json!({"languageVersion":"CSharp2"}), generic)).is_empty());
    assert!(!diagnostics(&serve(json!({"languageVersion":"CSharp1"}), generic)).is_empty());
}

#[test]
fn rejected_files_give_exit_code_1() {
    let directory = std::env::temp_dir().join(format!("csnitride program {}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let (good, bad) = (directory.join("good.cs"), directory.join("bad.cs"));
    std::fs::write(&good, "class C { }\n").unwrap();
    std::fs::write(&bad, "class C {\n").unwrap();
    let run = |arguments: &[&std::ffi::OsStr]| {
        Command::new(env!("CARGO_BIN_EXE_csnitride"))
            .args(arguments)
            .output()
            .unwrap()
    };
    let accepted = run(&["parse".as_ref(), "14".as_ref(), good.as_ref()]);
    assert_eq!(accepted.status.code(), Some(0));
    let both = run(&["parse".as_ref(), "14".as_ref(), good.as_ref(), bad.as_ref()]);
    assert_eq!(both.status.code(), Some(1));
    assert_eq!(String::from_utf8(both.stdout).unwrap().lines().count(), 2);
    let prepared = run(&["prepare".as_ref(), "csharp7_3".as_ref()]);
    let prepared: Value = serde_json::from_slice(&prepared.stdout).unwrap();
    assert_eq!(prepared["start"], "CSharp.CompilationUnits.CompilationUnit");
    // As CSNitrogen's parity tool calls it.
    let output = directory.join("prepared.json");
    let written = run(&[
        "prepare".as_ref(),
        "7.3".as_ref(),
        "--output".as_ref(),
        output.as_ref(),
    ]);
    assert_eq!(written.status.code(), Some(0), "{written:?}");
    let text = std::fs::read_to_string(&output).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), prepared);
    let unknown = run(&["parse".as_ref(), "99".as_ref(), good.as_ref()]);
    assert_eq!(unknown.status.code(), Some(2));
    std::fs::remove_dir_all(&directory).unwrap();
}

/// The outline's paths, deepest only.
fn outline(messages: &[Value]) -> Vec<String> {
    fn add(symbols: &Value, above: &str, out: &mut Vec<String>) {
        for symbol in symbols.as_array().unwrap() {
            let path = format!("{above}{}", symbol["name"].as_str().unwrap());
            match symbol["children"].as_array().unwrap().is_empty() {
                true => out.push(path),
                false => add(&symbol["children"], &format!("{path}/"), out),
            }
        }
    }
    let mut out = Vec::new();
    let response = messages.iter().find(|m| m["id"] == 2).unwrap();
    add(&response["result"], "", &mut out);
    out
}

#[test]
fn the_outline_lists_every_kind_of_declaration() {
    let source = "namespace A.B { class C<T> { const int K = 1; int f, g = 2; event E e; event E e2 { add { } remove { } } int P { get; set; } int PE => 1; int this[int i] { get { return 1; } } C(int a) { } ~C() { } void M<U>(int x) { int local = 1; int L() => 1; async Task AL() { } static extern void XL(); } public static C operator +(C a, C b) => a; public static implicit operator long(C a) => 1; unsafe struct S { fixed int fb[4]; } } interface I { void Q(); int R { get; } event E ev; } enum En { One, Two = 2 } enum Eb : Named { Three } delegate void D(int a); record Rec(int A) { int x; } }";
    let expected = [
        "C/K", "C/f", "C/g", "C/e", "C/e2", "C/P", "C/PE", "C/this", "C/C", "C/C", "C/M/L",
        "C/M/AL", "C/M/XL", "C/long", "C/S/fb", "I/Q", "I/R", "I/ev", "En/One", "En/Two",
        "Eb/Three", "D", "Rec/x",
    ];
    let expected: Vec<_> = expected.iter().map(|path| format!("A.B/{path}")).collect();
    let messages = serve(json!({}), source);
    assert_eq!(diagnostics(&messages), Vec::<Value>::new());
    assert_eq!(outline(&messages), expected);
    let top = serve(
        json!({"languageVersion":"CSharp15"}),
        "namespace N; union U(int, string) { void M() { } }",
    );
    assert_eq!(outline(&top), ["N/U/M"]);
}

/// C# 6 `nameof(P)` is both a nameof expression and an invocation.
#[test]
fn tied_extensible_alternatives_are_an_error_not_a_failed_parse() {
    let messages = serve(
        json!({"languageVersion":"CSharp6"}),
        "class C { string N => nameof(P); }",
    );
    let errors = diagnostics(&messages);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0]["severity"], 1);
    assert_eq!(
        errors[0]["range"]["start"],
        json!({"line":0,"character":22})
    );
}

/// Visual Studio often writes a byte-order mark.
#[test]
fn a_byte_order_mark_is_whitespace() {
    let directory = std::env::temp_dir().join(format!("csnitride-bom-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let plain = directory.join("plain.cs");
    let marked = directory.join("marked.cs");
    let twice = directory.join("twice.cs");
    std::fs::write(&twice, "class C { }\u{feff}").unwrap();
    let run = |version: &str, file: &std::path::Path| -> Value {
        let output = Command::new(env!("CARGO_BIN_EXE_csnitride"))
            .args(["parse", version])
            .arg(file)
            .output()
            .unwrap();
        let mut observation: Value = serde_json::from_slice(&output.stdout).unwrap();
        observation.as_object_mut().unwrap().remove("file");
        observation
    };
    for text in [
        "class C { }\n",
        "class C { }\n#if A\nclass B { }\n#endif\n",
        "#if A\nclass B { }\n#endif\nclass C { }\n",
    ] {
        std::fs::write(&plain, format!("   {text}")).unwrap();
        std::fs::write(&marked, format!("\u{feff}{text}")).unwrap();
        for version in ["1", "4", "7.3", "14", "15"] {
            let marked = run(version, &marked);
            assert_eq!(marked["ok"], true, "{version}: {text}: {marked}");
            let plain = run(version, &plain);
            assert!(plain["nodes"].is_array());
            assert_eq!(marked["nodes"], plain["nodes"], "{version}: {text}");
        }
    }
    // Only the first one is a mark.
    assert_eq!(run("14", &twice)["ok"], false);
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_version_can_be_a_number_in_the_settings() {
    let messages = serve(json!({"languageVersion": 7.3}), "record R;\n");
    assert!(!diagnostics(&messages).is_empty());
    assert!(!messages.iter().any(|m| m["method"] == "window/showMessage"));
    let messages = serve(json!({"languageVersion": "14"}), "record R;\n");
    assert!(diagnostics(&messages).is_empty());
}
