//! The one binary: the first word picks the part, each part keeps its old arguments.

use andoza::bsl_text;
use std::path::Path;
use std::process::{Command, Output};

fn studio(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_1studio-cli")).args(args).output().unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

#[test]
fn help_lists_every_part() {
    for args in [&[][..], &["help"], &["--help"]] {
        let o = studio(args);
        assert!(o.status.success());
        let t = out(&o);
        for part in ["base", "release", "convert", "check", "read", "mcp"] {
            assert!(t.contains(&format!("\n  {part} ")), "{part} missing:\n{t}");
        }
    }
    assert!(out(&studio(&["-V"])).starts_with("1studio-cli 0."));
    let o = studio(&["bogus"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(out(&o).contains("неизвестная команда «bogus»"));
}

#[test]
fn every_part_answers_help_under_its_new_name() {
    for (part, expect) in [
        ("base", "1studio-cli base "),
        ("release", "1studio-cli release"),
        ("convert", "1studio-cli convert"),
        ("read", "1studio-cli read"),
    ] {
        let o = studio(&[part, "--help"]);
        assert!(o.status.success(), "{part}: {}", out(&o));
        assert!(out(&o).contains(expect), "{part}:\n{}", out(&o));
    }
    assert!(out(&studio(&["convert", "--help"])).contains("xml2epf"));
    assert!(out(&studio(&["read", "--help"])).contains("tables"));
}

#[test]
fn convert_and_check_without_1c() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/onec-convert/tests/fixtures");
    let tmp = tempfile::tempdir().unwrap();
    let epf = tmp.path().join("Tool.epf");
    let o = studio(&["convert", "xml2epf", fixtures.join("tool-xml").to_str().unwrap(), epf.to_str().unwrap()]);
    assert!(o.status.success(), "{}", out(&o));
    assert!(epf.metadata().unwrap().len() > 1000);
    let o = studio(&["convert", "detect", epf.to_str().unwrap()]);
    assert!(o.status.success(), "{}", out(&o));

    let bsl = tmp.path().join("Module.bsl");
    std::fs::write(&bsl, bsl_text! {
        |Процедура Тест()
        |  А = 1;
        |КонецПроцедуры
        |
    }).unwrap();
    let o = studio(&["check", bsl.to_str().unwrap()]);
    assert!(matches!(o.status.code(), Some(0 | 1)), "{}", out(&o));
}

#[test]
fn read_reports_a_missing_file() {
    let o = studio(&["read", "info", "/nonexistent/1Cv8.1CD"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(out(&o).contains("ошибка"), "{}", out(&o));
}

#[test]
fn edtconv_alias_is_the_converter() {
    let edtconv = Path::new(env!("CARGO_BIN_EXE_1studio-cli")).with_file_name(format!("edtconv{}", std::env::consts::EXE_SUFFIX));
    if !edtconv.is_file() {
        return; // built by `cargo build` of the workspace; `cargo test -p onestudio-cli` alone may skip it
    }
    let o = Command::new(edtconv).arg("--help").output().unwrap();
    assert!(String::from_utf8_lossy(&o.stdout).contains("xml2epf"));
}

/// `1studio-cli mcp` introduces itself to MCP clients as "1studio" with the program's version.
#[test]
fn mcp_server_info_is_1studio_with_the_cli_version() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let work = tempfile::tempdir().unwrap();
    let mut p = Command::new(env!("CARGO_BIN_EXE_1studio-cli"))
        .arg("mcp")
        .env("ONEC_WORK", work.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = p.stdin.take().unwrap();
    writeln!(
        stdin,
        r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"2025-06-18","capabilities":{{}},"clientInfo":{{"name":"test","version":"0"}}}}}}"#
    )
    .unwrap();
    let mut line = String::new();
    BufReader::new(p.stdout.take().unwrap()).read_line(&mut line).unwrap();
    drop(stdin);
    let _ = p.wait();
    let init: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(init["result"]["serverInfo"]["name"], "1studio", "{line}");
    assert_eq!(init["result"]["serverInfo"]["version"], env!("CARGO_PKG_VERSION"), "{line}");
}
