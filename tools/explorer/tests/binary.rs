//! Runs the built binary end to end.
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    process::{Command, Stdio},
    time::Duration,
};

const BIN: &str = env!("CARGO_BIN_EXE_watad-explorer");

#[test]
fn export_json_prints_the_snapshot() {
    let out = Command::new(BIN).arg("--export-json").output().unwrap();
    assert!(out.status.success());
    let graph: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    // The page refuses any schema but the one it was written for.
    let schema = graph["schema"].as_u64().unwrap();
    let page = include_str!("../web/app.js");
    assert!(page.contains(&format!("DATA.schema!=={schema})")));
    assert!(!graph["circles"].as_array().unwrap().is_empty());
    assert!(!graph["contexts"].as_array().unwrap().is_empty());
}

#[test]
fn bad_arguments_fail() {
    let out = Command::new(BIN).arg("--nope").output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("usage"));
}

#[test]
fn the_server_answers_on_the_port_it_reports() {
    let mut child = Command::new(BIN)
        .args(["--port", "0"])
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stderr.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let result = (|| {
        let address = line
            .split("http://")
            .nth(1)?
            .split_whitespace()
            .next()?
            .to_string();
        let mut client = TcpStream::connect(&address).ok()?;
        client
            .set_read_timeout(Some(Duration::from_secs(10)))
            .ok()?;
        client
            .write_all(format!("GET /health HTTP/1.1\r\nHost: {address}\r\n\r\n").as_bytes())
            .ok()?;
        let mut reply = String::new();
        client.read_to_string(&mut reply).ok()?;
        Some(reply)
    })();
    child.kill().unwrap();
    child.wait().unwrap();
    let reply = result.unwrap_or_else(|| panic!("no reply; stderr: {line}"));
    assert!(reply.starts_with("HTTP/1.1 200 OK\r\n"), "{reply}");
    assert!(reply.ends_with("\r\n\r\nok\n"));
}
