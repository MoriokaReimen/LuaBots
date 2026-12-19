//! Integration tests for `specs/game-window/requirement.md`: AC-6, AC-16 and
//! the `luabots-sim` half of AC-22 (the template against the fifteen
//! built-in enemies).
//!
//! Every `luabots` case ends before a window opens. The other ACs are manual
//! or covered by the unit tests in `src/hud.rs` and `src/script.rs`.

use std::process::Command;

/// Absolute path of a fixture in `specs/battle/`.
fn fx(name: &str) -> String {
    format!("{}/specs/battle/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// Runs the binary `exe` from the repository root and returns (stdout,
/// stderr, exit code).
fn run_exe(exe: &str, args: &[&str]) -> (String, String, i32) {
    let out = Command::new(exe)
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        // No display: a faulty binary fails instead of opening a window.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .output()
        .expect("binary starts");
    (
        String::from_utf8(out.stdout).expect("stdout is UTF-8"),
        String::from_utf8(out.stderr).expect("stderr is UTF-8"),
        out.status.code().expect("exit code"),
    )
}

/// A `luabots` call with wrong arguments (contract C-3): empty stdout, exit
/// code 2 and a message on stderr, whose text is not specified.
fn check_usage_error(args: &[&str]) {
    let (stdout, stderr, code) = run_exe(env!("CARGO_BIN_EXE_luabots"), args);
    assert_eq!((stdout.as_str(), code), ("", 2), "stderr: {stderr}");
    assert!(!stderr.is_empty());
}

#[test]
fn ac_6_seed_that_is_not_a_number_is_a_usage_error() {
    check_usage_error(&["--seed", "abc"]);
}

#[test]
fn ac_16_a_file_argument_is_a_usage_error() {
    check_usage_error(&["idle.lua"]);
}

#[test]
fn fr_1_two_valid_lua_files_are_a_usage_error() {
    // The arguments of the old command: no file is accepted any more.
    check_usage_error(&[&fx("idle.lua"), &fx("idle.lua")]);
}

#[test]
fn fr_1_file_arguments_after_a_seed_are_a_usage_error() {
    check_usage_error(&["--seed", "1", &fx("idle.lua"), &fx("idle.lua")]);
}

#[test]
fn ac_22_template_runs_a_match_against_the_fifteen_built_in_enemies() {
    let enemies = [
        "bots/hunter.lua",
        "bots/patrol.lua",
        "bots/sitting-duck.lua",
        "bots/ace.lua",
        "bots/combat.lua",
    ];
    let mut args = vec!["--seed", "1", "bots/template.lua"];
    for _ in 0..3 {
        args.extend(enemies);
    }
    assert_eq!(args.len(), 18);
    let (_, stderr, code) = run_exe(env!("CARGO_BIN_EXE_luabots-sim"), &args);
    assert_eq!((stderr.as_str(), code), ("", 0));
}
