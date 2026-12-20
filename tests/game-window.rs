//! Integration tests for `specs/game-window/requirement.md`: AC-6, AC-16,
//! the `luabots-sim` half of AC-22 (the template against the fifteen
//! built-in enemies), AC-46 (each enemy file of FR-53 to FR-57 runs a match),
//! AC-53 (the sixteen files run a match for the seeds 1 to 5) and AC-60 (the
//! phantom, the berserker and the vulture beat the brawler).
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

/// The 16 files of AC-22: the template and the fifteen built-in enemies.
const SIXTEEN_FILES: [&str; 16] = [
    "bots/template.lua",
    "bots/hunter.lua",
    "bots/patrol.lua",
    "bots/sitting-duck.lua",
    "bots/ace.lua",
    "bots/combat.lua",
    "bots/brawler.lua",
    "bots/sniper.lua",
    "bots/rocketeer.lua",
    "bots/turtle.lua",
    "bots/skirmisher.lua",
    "bots/phantom.lua",
    "bots/berserker.lua",
    "bots/vulture.lua",
    "bots/hunter.lua",
    "bots/patrol.lua",
];

/// Runs `luabots-sim --seed <seed>` with [`SIXTEEN_FILES`] and checks that
/// it ends without an error. The ACs do not give stdout.
fn check_sixteen_files_run_a_match(seed: &str) {
    let mut args = vec!["--seed", seed];
    args.extend(SIXTEEN_FILES);
    let (_, stderr, code) = run_exe(env!("CARGO_BIN_EXE_luabots-sim"), &args);
    assert_eq!((stderr.as_str(), code), ("", 0), "seed {seed}");
}

#[test]
fn ac_22_template_runs_a_match_against_the_fifteen_built_in_enemies() {
    check_sixteen_files_run_a_match("1");
}

#[test]
fn ac_53_sixteen_files_run_a_match_without_error_for_seeds_1_to_5() {
    for seed in ["1", "2", "3", "4", "5"] {
        check_sixteen_files_run_a_match(seed);
    }
}

/// AC-46: the enemy file `bots/<file>` runs a match against the hunter, the
/// patrol and the sitting duck without an error. The AC does not give stdout.
fn check_new_enemy_runs_a_match(file: &str) {
    let path = format!("bots/{file}");
    let args = [
        "--seed",
        "1",
        &path,
        "bots/hunter.lua",
        "bots/patrol.lua",
        "bots/sitting-duck.lua",
    ];
    let (_, stderr, code) = run_exe(env!("CARGO_BIN_EXE_luabots-sim"), &args);
    assert_eq!((stderr.as_str(), code), ("", 0));
}

#[test]
fn ac_46_brawler_runs_a_match_without_error() {
    check_new_enemy_runs_a_match("brawler.lua");
}

#[test]
fn ac_46_sniper_runs_a_match_without_error() {
    check_new_enemy_runs_a_match("sniper.lua");
}

#[test]
fn ac_46_rocketeer_runs_a_match_without_error() {
    check_new_enemy_runs_a_match("rocketeer.lua");
}

#[test]
fn ac_46_turtle_runs_a_match_without_error() {
    check_new_enemy_runs_a_match("turtle.lua");
}

#[test]
fn ac_46_skirmisher_runs_a_match_without_error() {
    check_new_enemy_runs_a_match("skirmisher.lua");
}

/// AC-60: `bots/<file>` as robot 1 runs a match against the brawler without
/// an error for each seed from 1 to 5, and wins at least 4 of them.
fn check_beats_the_brawler(file: &str) {
    let path = format!("bots/{file}");
    let run = &|seed: u32| {
        let args = ["--seed", &seed.to_string(), &path, "bots/brawler.lua"];
        let (stdout, stderr, code) = run_exe(env!("CARGO_BIN_EXE_luabots-sim"), &args);
        assert_eq!((stderr.as_str(), code), ("", 0), "seed {seed}");
        stdout.lines().any(|line| line == "result: win 1")
    };
    // One thread per seed: the debug build is slow.
    let wins = std::thread::scope(|scope| {
        let runs = [1, 2, 3, 4, 5].map(|seed| scope.spawn(move || run(seed)));
        runs.map(|handle| handle.join().expect("match runs without an error"))
    });
    let count = wins.iter().filter(|won| **won).count();
    assert!(count >= 4, "{file} won seeds 1 to 5: {wins:?}");
}

#[test]
fn ac_60_phantom_beats_the_brawler() {
    check_beats_the_brawler("phantom.lua");
}

#[test]
fn ac_60_berserker_beats_the_brawler() {
    check_beats_the_brawler("berserker.lua");
}

#[test]
fn ac_60_vulture_beats_the_brawler() {
    check_beats_the_brawler("vulture.lua");
}
