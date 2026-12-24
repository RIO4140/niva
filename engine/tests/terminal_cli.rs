use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn fresh_dir() -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("niva-terminal-{}-{}", std::process::id(), n));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(dir: &PathBuf, args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_niva"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn terminal_version() {
    let dir = fresh_dir();
    let (out, _, code) = run(&dir, &["--نسخة"]);
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "محرك نيفا ١٫٠٫٠");
}

#[test]
fn terminal_help_lists_repl_and_script_use() {
    let dir = fresh_dir();
    let (out, _, code) = run(&dir, &["--مساعدة"]);
    assert_eq!(code, 0);
    assert!(out.contains("--تفاعلي"), "{}", out);
    assert!(out.contains("--نسخة"), "{}", out);
    assert!(out.contains("برنامج.نيفا"), "{}", out);
}

#[test]
fn terminal_runs_script_file() {
    let dir = fresh_dir();
    fs::write(dir.join("hello.نيفا"), "اطبع ٦ * ٧\n").unwrap();
    let (out, err, code) = run(&dir, &["hello.نيفا"]);
    assert_eq!(code, 0, "{}", err);
    assert_eq!(out.trim(), "٤٢");
}

#[test]
fn terminal_missing_script_exits_127() {
    let dir = fresh_dir();
    let (_, _, code) = run(&dir, &["missing.نيفا"]);
    assert_eq!(code, 127);
}

#[test]
fn terminal_unknown_flag_exits_2() {
    let dir = fresh_dir();
    let (_, err, code) = run(&dir, &["--unknown-flag"]);
    assert_eq!(code, 2);
    assert!(err.contains("خيار غير معروف"), "{}", err);
}

#[test]
fn terminal_repl_session_via_stdin() {
    let dir = fresh_dir();
    let mut child = Command::new(env!("CARGO_BIN_EXE_niva"))
        .arg("--تفاعلي")
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all("س = ٥\nس * ٢\n:خروج\n".as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code().unwrap_or(-1), 0);
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(stdout.contains("١٠\n"), "{}", stdout);
    assert!(stdout.contains("~ $ "), "{}", stdout);
}
