//! Integration tests for `specs/game-window/requirement.md`: AC-1 to AC-6.
//!
//! Every case ends before a window opens. The other ACs are manual or
//! covered by the unit tests in `src/hud.rs`.

use std::process::Command;

/// Absolute path of a fixture in `specs/battle/`.
fn fx(name: &str) -> String {
    format!("{}/specs/battle/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// Runs `luabots` and returns (stdout, stderr, exit code).
fn run(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_luabots"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        // No display: a faulty binary fails instead of opening a window.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .output()
        .expect("luabots starts");
    (
        String::from_utf8(out.stdout).expect("stdout is UTF-8"),
        String::from_utf8(out.stderr).expect("stderr is UTF-8"),
        out.status.code().expect("exit code"),
    )
}

/// Whole output of a run: empty stdout, `stderr` and exit `code`.
fn check(args: &[&str], stderr: &str, code: i32) {
    assert_eq!(run(args), (String::new(), stderr.to_string(), code));
}

#[test]
fn ac_1_no_arguments_is_a_usage_error() {
    check(&[], "error: expected 2 to 8 Lua files, got 0\n", 2);
}

#[test]
fn ac_2_one_lua_file_is_a_usage_error() {
    check(
        &[&fx("idle.lua")],
        "error: expected 2 to 8 Lua files, got 1\n",
        2,
    );
}

#[test]
fn ac_3_missing_file_is_reported() {
    let missing = fx("missing.lua");
    check(
        &[&fx("idle.lua"), &missing],
        &format!("error: {missing}: cannot read file\n"),
        1,
    );
}

#[test]
fn ac_4_file_without_update_is_reported() {
    let path = fx("no-update.lua");
    check(
        &[&path, &fx("idle.lua")],
        &format!("error: {path}: function 'update' is not defined\n"),
        1,
    );
}

#[test]
fn ac_5_syntax_error_is_reported_on_one_line() {
    let path = fx("syntax-error.lua");
    let (stdout, stderr, code) = run(&[&fx("idle.lua"), &path]);
    assert_eq!((stdout.as_str(), code), ("", 1), "stderr: {stderr}");
    assert!(
        stderr.starts_with(&format!("error: {path}: ")),
        "stderr: {stderr}"
    );
    assert!(stderr.ends_with('\n'), "stderr: {stderr}");
    assert_eq!(stderr.lines().count(), 1, "stderr: {stderr}");
}

#[test]
fn ac_6_seed_that_is_not_a_number_is_a_usage_error() {
    let idle = fx("idle.lua");
    let (stdout, stderr, code) = run(&["--seed", "abc", &idle, &idle]);
    assert_eq!((stdout.as_str(), code), ("", 2), "stderr: {stderr}");
    // Contract C-3: a message goes to stderr; its text is not specified.
    assert!(!stderr.is_empty());
}
